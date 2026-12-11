import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { realpathSync } from "node:fs";
import { values as root } from "./root-matrix.mjs";
import { values as nested } from "@keld/gh502-probe-dependency";
import { app as publicApi } from "@keld/api";
import { app as internalApi } from "@keld/api/internal/app";
import * as link from "@keld/api/internal/link";
import * as kipc from "@keld/kipc";

const expectedDefault = [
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
];
// GH-565 named diagnostic and version helpers are not default members.
const expectedNamed = [
  ...expectedDefault,
  "ELECTRON_VERSION_SHIM",
  "UNSUPPORTED_MEMBER_CODE",
  "UnsupportedMemberError",
  "isCallError",
  "isUnsupportedMemberError",
].sort();
const canonical = root[0][3];
const app = root[0][1].app;
const entry = realpathSync(fileURLToPath(root[0][5]));
let observations = 0;
for (const [caller, rows] of [
  ["app", root],
  ["dependency", nested],
]) {
  for (const [specifier, def, named, ns, required, url, requirePath] of rows) {
    for (const actual of [def.app, named, ns.app, required.app]) {
      assert.equal(actual, app, caller + ": " + specifier);
      observations++;
    }
    assert.deepEqual(
      Object.keys(def).sort(),
      expectedDefault,
      "public default member set",
    );
    assert.deepEqual(
      Object.keys(ns)
        .filter((key) => key !== "default")
        .sort(),
      expectedNamed,
      "public namespace parity",
    );
    for (const key of expectedNamed) {
      assert.equal(ns[key], canonical[key], "named alias identity: " + key);
      assert.equal(
        required[key],
        canonical[key],
        "require alias identity: " + key,
      );
    }
    for (const key of expectedDefault)
      assert.equal(def[key], canonical[key], "default alias identity: " + key);
    assert.equal(realpathSync(fileURLToPath(url)), entry);
    assert.equal(realpathSync(requirePath), entry);
  }
}
assert.equal(publicApi, internalApi);
assert.equal(
  canonical.isCallError,
  link.isCallError,
  "canonical API error guard",
);
assert.equal(
  canonical.isCallError,
  kipc.isCallError,
  "canonical transport error guard",
);
for (const key of [
  "FrameReader",
  "DrainSignal",
  "RECEIVE_POLICIES",
  "isCallError",
])
  assert.equal(link[key], kipc[key], "canonical transport identity: " + key);
console.log(
  JSON.stringify({
    observations,
    entry,
    members: expectedDefault,
    namedMembers: expectedNamed,
    platform: process.platform,
    arch: process.arch,
    runtime: typeof Bun === "undefined" ? "node" : "bun",
    version: typeof Bun === "undefined" ? process.version : Bun.version,
  }),
);
