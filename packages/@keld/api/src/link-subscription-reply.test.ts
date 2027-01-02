import assert from "node:assert/strict";
import { join } from "node:path";
import { test } from "bun:test";
import { APP_LINK_IO_DEADLINE_MS, withIoDeadline } from "@keld/kipc";

test("a failed window subscription rejects connect with its own error and closes the link", async () => {
  const child = Bun.spawn(
    [
      process.execPath,
      join(import.meta.dir, "link-subscription-reply.test-role.ts"),
    ],
    {
      env: { ...process.env, KELD_NATIVE_WINDOW_FACADE: "1" },
      stdin: "ignore",
      stdout: "pipe",
      stderr: "pipe",
    },
  );
  try {
    const [exit, stdout, stderr] = await withIoDeadline(
      Promise.all([
        child.exited,
        new Response(child.stdout).text(),
        new Response(child.stderr).text(),
      ]),
      APP_LINK_IO_DEADLINE_MS,
    );
    assert.equal(exit, 0, `${stdout}\n${stderr}`);
    assert.equal(stdout.trim(), "PASS 13 subscription failures");
    assert.equal(stderr, "");
  } finally {
    if (child.exitCode === null) child.kill();
    await child.exited;
  }
});
