/** Keep module mocks in a disposable child process. */
import { expect, test } from "bun:test";
import { join } from "node:path";
import {
  APP_LINK_IO_DEADLINE_MS,
  withIoDeadline,
} from "../../kipc/src/transport.ts";

test("original window uses the selected Host Create and correlated LoadUrl terminal", async () => {
  const child = Bun.spawn(
    [
      process.execPath,
      join(import.meta.dir, "original-window-load-url.test-role.ts"),
    ],
    { stdin: "ignore", stdout: "pipe", stderr: "pipe" },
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
    expect({ exit, stdout: stdout.trim(), stderr }).toEqual({
      exit: 0,
      stdout: "PASS original-window-load-url",
      stderr:
        "KELD window: preload execution is not yet implemented for this native window\n",
    });
  } finally {
    if (child.exitCode === null) child.kill();
    await child.exited;
  }
});
