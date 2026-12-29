import { expect, test } from "bun:test";
import { withIoDeadline } from "./transport.ts";

const fixturePath = Bun.fileURLToPath(
  new URL("../test/layout-source-finalization.fixture.ts", import.meta.url),
);

// Risky resource lifetimes run in isolated children, with exact success output
// and exit status. Every fixture also keeps separate emergency cleanup.
for (const mode of [
  "unowned",
  "cancel-eof",
  "owned",
  "retry",
  "pending",
  "outer",
  "outer-unowned",
  "method-owner",
  "native-pipe",
  "pending-read",
  "stderr-finalizer-accessor",
]) {
  test(`layout source finalization: ${mode}`, async () => {
    const deadlineAt = performance.now() + 15_000;
    const child = Bun.spawn([process.execPath, fixturePath, mode], {
      stdout: "pipe",
      stderr: "pipe",
    });
    const observations = [
      child.exited,
      new Response(child.stdout).text(),
      new Response(child.stderr).text(),
    ] as const;
    // Retain both pipe reads even if the first observation rejects.
    const terminal = Promise.allSettled(observations);
    let primary: { error: unknown } | undefined;
    try {
      const [status, stdout, stderr] = await withIoDeadline(
        Promise.all(observations),
        10_000,
      );
      expect(stderr).toBe("");
      expect(status).toBe(0);
      expect(stdout).toBe(`FINALIZATION_OK ${mode}\n`);
    } catch (error) {
      primary = { error };
    }

    const cleanupErrors: unknown[] = [];
    try {
      if (child.exitCode === null && child.signalCode === null) child.kill();
    } catch (error) {
      cleanupErrors.push(error);
    }
    try {
      const outcomes = await withIoDeadline(
        terminal,
        Math.max(0, deadlineAt - performance.now()),
      );
      for (const outcome of outcomes)
        if (
          outcome.status === "rejected" &&
          (primary === undefined || outcome.reason !== primary.error)
        )
          cleanupErrors.push(outcome.reason);
    } catch (error) {
      cleanupErrors.push(error);
    }

    if (cleanupErrors.length !== 0)
      throw new AggregateError(
        primary === undefined
          ? cleanupErrors
          : [primary.error, ...cleanupErrors],
        "layout fixture exit or stream cleanup failed",
        { cause: primary === undefined ? cleanupErrors[0] : primary.error },
      );
    if (primary !== undefined) throw primary.error;
  }, 15_000);
}
