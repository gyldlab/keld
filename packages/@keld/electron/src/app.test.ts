/**
 * Spawns fixtures that stub `LifecycleLink.connect` so the stub cannot leak
 * into `link.test.ts` (bun test keeps a process-wide module cache across files).
 */
import { afterEach, describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const fixtures = join(import.meta.dir, "..", "fixtures");

let child: ReturnType<typeof Bun.spawn> | undefined;

afterEach(() => {
  if (child && !child.killed) {
    try {
      child.kill();
    } catch {
      // already reaped
    }
  }
  child = undefined;
});

async function waitChildOrKill(
  proc: ReturnType<typeof Bun.spawn>,
  ms: number,
): Promise<{ stdout: string; stderr: string; code: number }> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    const finished = Promise.all([
      new Response(proc.stdout as ReadableStream<Uint8Array>).text(),
      new Response(proc.stderr as ReadableStream<Uint8Array>).text(),
      proc.exited,
    ]).then(([stdout, stderr, code]) => ({ stdout, stderr, code }));
    const timeout = new Promise<never>((_, reject) => {
      timer = setTimeout(() => {
        reject(new Error(`app fixture did not exit within ${ms}ms`));
      }, ms);
    });
    return await Promise.race([finished, timeout]);
  } finally {
    if (timer !== undefined) clearTimeout(timer);
    if (!proc.killed) {
      try {
        proc.kill();
      } catch {
        // already reaped
      }
    }
  }
}

describe("app.quit vs Electron void", () => {
  test("native facade refuses pre-Ready Quit when its Host census is not yet trusted", async () => {
    child = Bun.spawn({
      cmd: ["bun", "./quit_native_before_ready.ts"],
      cwd: fixtures,
      stdout: "pipe",
      stderr: "pipe",
      env: { ...process.env, KELD_NATIVE_WINDOW_FACADE: "1" },
    });
    const { stdout, stderr, code } = await waitChildOrKill(child, 4_000);
    expect(code).toBe(0);
    expect(stderr).toBe("");
    expect(stdout).toContain("KELD_QUIT_BEFORE_NATIVE_READY_REFUSED");
  });

  test("delayed LastWindowClosed cannot default-quit a newly created native window", async () => {
    child = Bun.spawn({
      cmd: ["bun", "./quit_stale_last_window_closed.ts"],
      cwd: fixtures,
      stdout: "pipe",
      stderr: "pipe",
      env: { ...process.env, KELD_NATIVE_WINDOW_FACADE: "1" },
    });
    const { stdout, stderr, code } = await waitChildOrKill(child, 4_000);
    expect(code).toBe(0);
    expect(stderr).toBe("");
    expect(stdout).toContain("KELD_QUIT_STALE_LAST_WINDOW_SAFE");
  });

  test("returns Promise<void> so unset KELD_APP_LINK is KELD-IPC-007, not silent void", async () => {
    const prev = process.env.KELD_APP_LINK;
    delete process.env.KELD_APP_LINK;
    try {
      const { app } = await import("./app");
      const result = app.quit();
      expect(result).toBeInstanceOf(Promise);
      await expect(result).rejects.toThrow("KELD-IPC-007");
    } finally {
      if (prev === undefined) {
        delete process.env.KELD_APP_LINK;
      } else {
        process.env.KELD_APP_LINK = prev;
      }
    }
  });
});

describe("Electron ready event over the shared lifecycle owner", () => {
  test("a ready listener alone starts shared-link readiness observation, isolated from a throwing one", async () => {
    child = Bun.spawn({
      cmd: ["bun", "./ready_listener_only.ts"],
      cwd: fixtures,
      stdout: "pipe",
      stderr: "pipe",
      env: {
        ...process.env,
        KELD_APP_LINK: `1#${"ab".repeat(32)}`,
      },
    });
    const { stdout, stderr, code } = await waitChildOrKill(child, 4_000);
    expect(stderr).toBe("");
    expect(code).toBe(0);
    expect(stdout).toContain("KEL142_READY_LISTENER_ONLY");
    expect(stdout).toContain("KEL72_READY_SECOND");
    expect(stdout).toContain("KEL142_CONNECT_CALLS=1");
  });

  test("quit opening the shared link still delivers the host Ready event", async () => {
    child = Bun.spawn({
      cmd: ["bun", "./ready_via_quit.ts"],
      cwd: fixtures,
      stdout: "pipe",
      stderr: "pipe",
      env: {
        ...process.env,
        KELD_APP_LINK: `1#${"ab".repeat(32)}`,
      },
    });
    const { stdout, stderr, code } = await waitChildOrKill(child, 4_000);
    expect(stderr).toBe("");
    expect(code).toBe(0);
    expect(stdout).toContain("KEL142_READY_VIA_QUIT");
    expect(stdout).toContain("KEL142_CONNECT_CALLS=1");
  });
});

describe("app.whenReady on link death", () => {
  test("rejects whenReady, and keeps rejecting without a reconnect, when onLinkDead runs before connect() returns", async () => {
    child = Bun.spawn({
      cmd: ["bun", "./app_sync_link_dead.ts"],
      cwd: fixtures,
      stdout: "pipe",
      stderr: "pipe",
      env: {
        ...process.env,
        KELD_APP_LINK: `1#${"ab".repeat(32)}`,
      },
    });
    const { stdout, stderr, code } = await waitChildOrKill(child, 8_000);
    expect(stderr).toBe("");
    expect(code).toBe(0);
    expect(stdout).toContain("KEL72_SYNC_DEAD");
    expect(stdout).toContain("KEL72_SYNC_DEAD_STICKY");
    expect(stdout).toContain("KEL72_CONNECT_CALLS=1");
  }, 10_000);

  test("rejects pending whenReady after HELLO-then-death, and keeps rejecting without a reconnect", async () => {
    child = Bun.spawn({
      cmd: ["bun", "./app_link_death.ts"],
      cwd: fixtures,
      stdout: "pipe",
      stderr: "pipe",
      env: {
        ...process.env,
        KELD_APP_LINK: `1#${"ab".repeat(32)}`,
      },
    });
    const { stdout, stderr, code } = await waitChildOrKill(child, 8_000);
    expect(stderr).toBe("");
    expect(code).toBe(0);
    expect(stdout).toContain("KEL72_WHEN_READY_DEAD");
    expect(stdout).toContain("KEL72_DEATH_STICKY");
    expect(stdout).toContain("KEL72_CONNECT_CALLS=1");
  }, 10_000);
});

describe("window-all-closed Electron default quit", () => {
  // The lifecycle corpus binds this exact test title to one passing case.
  // Execute both distinct fresh-process oracles within that registered case.
  test("LastWindowClosed default-quits with zero listeners, after last removeListener, and not while a listener remains", async () => {
    // Leave cleanup headroom inside Bun's 15-second test timeout.
    const deadline = performance.now() + 14_000;
    for (const scenario of ["immediate", "after-remove"] as const) {
      if (performance.now() >= deadline) {
        throw new Error("window-all-closed fixture budget elapsed before launch");
      }
      child = Bun.spawn({
        cmd: ["bun", "./window_all_closed_default.ts", scenario],
        cwd: fixtures,
        stdout: "pipe",
        stderr: "pipe",
        env: { ...process.env, KELD_APP_LINK: `1#${"ab".repeat(32)}` },
      });
      const remaining = Math.floor(deadline - performance.now());
      if (remaining <= 0) {
        throw new Error("window-all-closed fixture budget elapsed during launch");
      }
      const { stdout, stderr, code } = await waitChildOrKill(
        child,
        Math.min(8_000, remaining),
      );
      expect(stderr).toBe("");
      expect(code).toBe(0);
      if (scenario === "immediate") {
        expect(stdout).toContain("KEL72_DEFAULT_QUIT");
        expect(stdout).toContain("KEL72_ACCEPTED_QUIT_NOT_REPEATED");
      } else {
        expect(stdout).toContain("KEL72_DEFAULT_QUIT_AFTER_REMOVE");
        expect(stdout).not.toContain("KEL72_DEFAULT_QUIT\n");
      }
      expect(stdout).toContain("KEL72_WINDOW_ALL_CLOSED_SECOND");
      expect(stdout).toContain("KEL72_REMAINING");
      expect(stdout).not.toContain("KEL72_DROPPED_FIRED");
      expect(stdout).toContain("KEL72_QUIT_CALLS=1");
      expect(stdout).toContain("KEL72_QUIT_EVENTS=1");
    }
  }, 15_000);
});

describe("GH451 D2 local before-quit preflight", () => {
  for (const [scenario, native] of [
    ["veto", "0"],
    ["repeated-veto", "0"],
    ["reentrant-veto", "0"],
    ["throw-retry", "0"],
    ["listener-snapshot", "0"],
    ["coalesced-terminal-failure", "0"],
    ["missing-link-refusal", "0"],
    ["native-pre-ready-veto", "1"],
    ["native-pre-ready-refusal", "1"],
  ] as const) {
    test(scenario, async () => {
      const env: Record<string, string | undefined> = {
        ...process.env,
        KELD_NATIVE_WINDOW_FACADE: native,
      };
      delete env.KELD_APP_LINK;
      delete env.BUN_OPTIONS;
      delete env.NODE_OPTIONS;
      child = Bun.spawn({
        cmd: [process.execPath, "./quit_before_event_preflight.ts", scenario],
        cwd: fixtures,
        stdout: "pipe",
        stderr: "pipe",
        env,
      });
      const { stdout, stderr, code } = await waitChildOrKill(child, 4_000);
      expect(code).toBe(0);
      expect(stderr).toBe("");
      expect(JSON.parse(stdout)).toMatchObject({ scenario, status: "PASS" });
    });
  }
});

test("GH451 accepted legacy Quit notifies once under reentrant and later calls", async () => {
  child = Bun.spawn({
    cmd: [
      process.execPath,
      "./native_quit_requested.ts",
      "zero-duplicate-legacy",
    ],
    cwd: fixtures,
    stdout: "pipe",
    stderr: "pipe",
    env: { ...process.env, KELD_NATIVE_WINDOW_FACADE: "0" },
  });
  const { stdout, stderr, code } = await waitChildOrKill(child, 4_000);
  expect(code).toBe(0);
  expect(stderr).toBe("");
  expect(stdout).toContain(
    "PASS native-quit-requested-source zero-duplicate-legacy",
  );
});

test("GH451 accepted native Quit notifies once under reentrant and later calls", async () => {
  // Reuse the qualified schema-7 fixture and role selection from the existing
  // native Quit test. An env flag alone cannot admit a Host-selected Source.
  const installedFacts = JSON.parse(
    readFileSync(
      new URL(
        "../../kipc/test/fixtures/installed-launch-facts-v7.json",
        import.meta.url,
      ),
      "utf8",
    ),
  );
  const env: Record<string, string | undefined> = {
    ...process.env,
    KELD_NATIVE_WINDOW_FACADE: "1",
  };
  delete env.BUN_OPTIONS;
  delete env.NODE_OPTIONS;
  child = Bun.spawn({
    cmd: [
      process.execPath,
      "--no-install",
      "--no-env-file",
      `--define=__KELD_HOST_LAUNCH_FACTS__:${JSON.stringify(installedFacts)}`,
      "--define=__KELD_RUNTIME_PROCESS_FACTS__:true",
      "./native_quit_requested.ts",
      "zero-duplicate",
    ],
    cwd: fixtures,
    stdout: "pipe",
    stderr: "pipe",
    env,
  });
  const { stdout, stderr, code } = await waitChildOrKill(child, 4_000);
  expect(code).toBe(0);
  expect(stderr).toBe("");
  expect(stdout).toContain("PASS native-quit-requested-source zero-duplicate");
});
