import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { captureHostLaunchFacts } from "./launch-facts.ts";
import { decodeLifecycleEvent } from "./runtime-process.generated.ts";
const legacy = JSON.parse(
  readFileSync(
    new URL("../test/fixtures/installed-launch-facts-v7.json", import.meta.url),
    "utf8",
  ),
);
test("new schema9 exact shape must parse only in the proposed codec", () => {
  expect(
    captureHostLaunchFacts({
      ...legacy,
      schema: 9,
      menuQuitCapability: {
        contract: "gh451-menu-only/v1",
        pairSha256: "sha256:" + "1".repeat(64),
        permissionsSha256: "sha256:" + "2".repeat(64),
      },
    } as unknown)?.schema,
  ).toBe(9);
});
test("new menu event must be decoded by a separate qualified event codec", async () => {
  const bindings = await import("./runtime-process.generated.ts");
  const fn = (bindings as Record<string, unknown>).decodeMenuQuitIntent;
  expect(typeof fn).toBe("function");
  expect((fn as (bytes: Uint8Array) => unknown)(Uint8Array.of(3, 1))).toEqual(
    1n,
  );
});
test("old unit decoder still rejects extension payload", () => {
  expect(() => decodeLifecycleEvent(Uint8Array.of(3, 1))).toThrow(
    "KELD-IPC-003",
  );
});
