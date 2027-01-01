/**
 * GH-464 listener cells now exercise the composed GH-466 source registry.
 * Local EventEmitter delivery is not authenticated native renderer delivery.
 * The native corpus verdicts remain fail pending independent OS acceptance.
 */
import { describe, expect, test } from "bun:test";
import { default as electron, ipcMain } from "./index";

describe("GH-466 source listener registry; native acceptance remains pending", () => {
  test("ipc-main.on source: persistent listener preserves event and arguments", () => {
    const channel = "gh464-source-on";
    const event = Object.freeze({ sourceOnly: true });
    const seen: unknown[][] = [];
    const listener = (...args: unknown[]) => {
      seen.push(args);
    };
    try {
      expect(electron.ipcMain).toBe(ipcMain);
      expect(ipcMain.on(channel, listener)).toBe(ipcMain);
      expect(ipcMain.listeners(channel)).toEqual([listener]);
      ipcMain.emit(channel, event, "first", 1);
      ipcMain.emit(channel, event, "second", 2);
      expect(seen).toEqual([
        [event, "first", 1],
        [event, "second", 2],
      ]);
      expect(seen[0]![0]).toBe(event);
      expect(seen[1]![0]).toBe(event);
    } finally {
      ipcMain.removeAllListeners(channel);
    }
  });

  test("ipc-main.once source: one-shot listener is removed before reentrant emission", () => {
    const channel = "gh464-source-once";
    const event = Object.freeze({ sourceOnly: true });
    const seen: unknown[][] = [];
    try {
      expect(electron.ipcMain).toBe(ipcMain);
      expect(
        ipcMain.once(channel, (...args: unknown[]) => {
          seen.push(args);
          expect(ipcMain.listenerCount(channel)).toBe(0);
          ipcMain.emit(channel, event, "reentrant");
        }),
      ).toBe(ipcMain);
      ipcMain.emit(channel, event, "first");
      ipcMain.emit(channel, event, "second");
      expect(seen).toEqual([[event, "first"]]);
      expect(seen[0]![0]).toBe(event);
    } finally {
      ipcMain.removeAllListeners(channel);
    }
  });

  test("ipc-main.remove-listener source: removes only the named listener", () => {
    const channel = "gh464-source-remove-listener";
    const event = Object.freeze({ sourceOnly: true });
    const removed: unknown[][] = [];
    const retained: unknown[][] = [];
    const first = (...args: unknown[]) => {
      removed.push(args);
    };
    const second = (...args: unknown[]) => {
      retained.push(args);
    };
    try {
      expect(electron.ipcMain).toBe(ipcMain);
      ipcMain.on(channel, first);
      ipcMain.on(channel, second);
      expect(ipcMain.removeListener(channel, first)).toBe(ipcMain);
      expect(ipcMain.listeners(channel)).toEqual([second]);
      ipcMain.emit(channel, event, "kept");
      expect(removed).toEqual([]);
      expect(retained).toEqual([[event, "kept"]]);
      expect(retained[0]![0]).toBe(event);
    } finally {
      ipcMain.removeAllListeners(channel);
    }
  });
});

test("ipcMain keeps one invoke handler per channel and reports a second before a bad type", () => {
  const channel = "gh466-handler";
  const handler = () => 1;
  try {
    // The methods are own properties, so an application can destructure them.
    const { handle } = ipcMain;
    handle(channel, handler);
    expect(() => ipcMain.handle(channel, 42 as never)).toThrow(
      "KELD-COMPAT-098",
    );
    ipcMain.removeHandler(channel);
    expect(() => ipcMain.handle(channel, 42 as never)).toThrow(
      "KELD-COMPAT-099",
    );
    ipcMain.handleOnce(channel, handler);
    expect(() => ipcMain.handle(channel, handler)).toThrow("KELD-COMPAT-098");
  } finally {
    ipcMain.removeHandler(channel);
  }
});

test("a message on the channel named error does not raise in the main process", () => {
  expect(ipcMain.listenerCount("error")).toBe(1);
  expect(ipcMain.emit("error", new Error("from a renderer"))).toBe(true);
});
