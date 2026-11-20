// GH-1404 AC-11/AC-17. Source-only negative security oracle for Bun 1.4.4.
// PASS means an executable escaped the proposed Bun/JS-only graph gate.
// It is NEVER proof of installed-app admission, release readiness, or containment.
// Run on macOS arm64 with KELD_AC11_BUN=/absolute/pinned/bun:
//   node --test tools/gh1404_ac11_closed_loader_negative.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

const nativePlatform =
  process.platform === "darwin" && process.arch === "arm64";
const nativeTest = nativePlatform ? test : test.skip;
const bun = process.env.KELD_AC11_BUN || join(homedir(), ".bun/bin/bun");
if (nativePlatform) {
  const version = spawnSync(bun, ["--version"], {
    encoding: "utf8",
    timeout: 3000,
  });
  assert.equal(
    version.status,
    0,
    "this macOS source proof requires real pinned Bun",
  );
  assert.equal(
    version.stdout.trim(),
    "1.4.4",
    "no extrapolation beyond Bun 1.4.4",
  );
}

// Mirrors the actual worker-6 proposed installed Runtime launch defaults.
// The two stronger experimental switches are added only in the FFI probe.
const installedArgs = [
  "--config=/dev/null",
  "--tsconfig-override=/dev/null",
  "--no-env-file",
  "--no-install",
  "--no-addons",
];
function quietEnv() {
  return {
    HOME: homedir(),
    USER: process.env.USER || "keld-ac11",
    LOGNAME: process.env.LOGNAME || "keld-ac11",
    LANG: "C",
    PATH: "/usr/bin:/bin:/usr/sbin:/sbin",
    BUN_RUNTIME_TRANSPILER_CACHE_PATH: "0",
  };
}
function inFixture(callback) {
  const temporary = mkdtempSync(join(tmpdir(), "keld-ac11-closed-loader-"));
  const root = join(temporary, "qualified-root-simulation");
  mkdirSync(root);
  try {
    return callback({ temporary, root });
  } finally {
    rmSync(temporary, { recursive: true, force: true });
  }
}
function write(root, relative, source) {
  const destination = join(root, relative);
  mkdirSync(dirname(destination), { recursive: true });
  writeFileSync(destination, source);
}
function markerSource(marker, worker = false) {
  const lines = [
    "import { appendFileSync } from 'node:fs';",
    "appendFileSync('EXECUTED.txt', " + JSON.stringify(marker + "\n") + ");",
  ];
  if (worker) lines.push("postMessage('done');");
  return lines.join("\n") + "\n";
}
function launch(root, entry, options = {}) {
  write(root, "main.mjs", entry);
  const marker = join(root, "EXECUTED.txt");
  if (existsSync(marker)) rmSync(marker);
  const result = spawnSync(
    bun,
    [
      ...(options.flags || installedArgs),
      ...(options.extraFlags || []),
      ...(options.preload ? ["--preload=" + join(root, options.preload)] : []),
      "run",
      join(root, "main.mjs"),
    ],
    { cwd: root, env: quietEnv(), encoding: "utf8", timeout: 6000 },
  );
  return {
    code: result.status,
    signal: result.signal,
    stdout: result.stdout || "",
    stderr: result.stderr || "",
    marker: existsSync(marker) ? readFileSync(marker, "utf8") : "",
    error: result.error?.message || "",
  };
}
function runsMarker(result, marker) {
  assert.equal(result.code, 0, JSON.stringify(result));
  assert.equal(result.marker, marker + "\n", JSON.stringify(result));
  assert.equal(result.signal, null, JSON.stringify(result));
}
function hookSource() {
  // This hook is deliberately stronger than installed Keld: it attempts a
  // pre-evaluation denial. A real gate must be non-removable across Workers.
  return (
    "Bun.plugin({name:'audit-gate',setup(build){" +
    "build.onLoad({filter:/unlisted/}," +
    "()=>({contents:'throw new Error(String(123456))',loader:'js'}));}});\n"
  );
}

nativeTest(
  "preload hook denies an unlisted import, and removing it trips the marker oracle",
  () => {
    inFixture(({ root }) => {
      write(root, "guard.mjs", hookSource());
      write(root, "unlisted-module.mjs", markerSource("MISSING_HOOK"));
      const blocked = launch(root, 'await import("./unlisted-module.mjs");', {
        preload: "guard.mjs",
      });
      assert.notEqual(blocked.code, 0, JSON.stringify(blocked));
      assert.match(blocked.stderr, /123456/, JSON.stringify(blocked));
      assert.equal(
        blocked.marker,
        "",
        "hook refusal must be before evaluation",
      );
      // Negative mutant: remove only the hook, use identical code and environment.
      const withoutHook = launch(
        root,
        'await import("./unlisted-module.mjs");',
      );
      runsMarker(withoutHook, "MISSING_HOOK");
    });
  },
);

nativeTest(
  "application code clears the preload hook and evaluates an unlisted module",
  () => {
    inFixture(({ root }) => {
      write(root, "guard.mjs", hookSource());
      write(root, "unlisted-module.mjs", markerSource("CLEAR_ALL"));
      const outcome = launch(
        root,
        'Bun.plugin.clearAll(); await import("./unlisted-module.mjs");',
        { preload: "guard.mjs" },
      );
      runsMarker(outcome, "CLEAR_ALL");
    });
  },
);

nativeTest(
  "an unlisted Worker evaluates outside its parent's preload hook",
  () => {
    inFixture(({ root }) => {
      write(root, "guard.mjs", hookSource());
      write(root, "unlisted-worker.mjs", markerSource("WORKER_REALM", true));
      const entry = [
        "await new Promise((resolve, reject) => {",
        '  const worker = new Worker(new URL("./unlisted-worker.mjs", import.meta.url));',
        "  worker.onmessage = () => { worker.terminate(); resolve(); };",
        "  worker.onerror = (error) => { worker.terminate(); reject(error); };",
        "});",
      ].join("\n");
      runsMarker(launch(root, entry, { preload: "guard.mjs" }), "WORKER_REALM");
    });
  },
);

nativeTest(
  "sanitized, single-root launch imports an executable external file: URL",
  () => {
    inFixture(({ root, temporary }) => {
      // No package manager, ancestor node_modules, or app-tree mutation is used.
      write(temporary, "unlisted-outside.mjs", markerSource("EXTERNAL_FILE"));
      const outside = pathToFileURL(
        join(temporary, "unlisted-outside.mjs"),
      ).href;
      runsMarker(
        launch(root, "await import(" + JSON.stringify(outside) + ");", {
          extraFlags: ["--disallow-code-generation-from-strings=strict"],
        }),
        "EXTERNAL_FILE",
      );
      const evalControl = launch(
        root,
        [
          "try { eval('1 + 1'); }",
          "catch (error) { console.log('EVAL_DENIED:' + error.name); }",
        ].join("\n"),
        {
          extraFlags: ["--disallow-code-generation-from-strings=strict"],
        },
      );
      assert.equal(evalControl.code, 0, JSON.stringify(evalControl));
      assert.match(evalControl.stdout, /EVAL_DENIED:EvalError/);
      assert.equal(evalControl.marker, "");
    });
  },
);

nativeTest(
  "late unlisted source executes after a hypothetical startup graph census",
  async () => {
    const temporary = mkdtempSync(join(tmpdir(), "keld-ac11-late-loader-"));
    const root = join(temporary, "qualified-root-simulation");
    mkdirSync(root);
    try {
      write(
        root,
        "main.mjs",
        [
          "process.stdout.write('AC11_READY\\n');",
          "process.stdin.once('data', async () => {",
          "  await import('./late-unlisted.mjs');",
          "  process.stdout.write('AC11_DONE\\n');",
          "  process.stdin.pause();",
          "});",
        ].join("\n"),
      );
      const child = spawn(
        bun,
        [...installedArgs, "run", join(root, "main.mjs")],
        {
          cwd: root,
          env: quietEnv(),
          stdio: ["pipe", "pipe", "pipe"],
        },
      );
      const outcome = await new Promise((resolve, reject) => {
        let ready = false;
        let stdout = "";
        let stderr = "";
        const watchdog = setTimeout(() => {
          child.kill("SIGKILL");
          reject(new Error("late-load child exceeded its 6-second guard"));
        }, 6000);
        child.stdout.setEncoding("utf8");
        child.stderr.setEncoding("utf8");
        child.stdout.on("data", (chunk) => {
          stdout += chunk;
          if (!ready && stdout.includes("AC11_READY\n")) {
            ready = true;
            // This file is created only AFTER Bun confirms the generation is live.
            write(root, "late-unlisted.mjs", markerSource("LATE_EXECUTION"));
            child.stdin.end("go\n");
          }
        });
        child.stderr.on("data", (chunk) => {
          stderr += chunk;
        });
        child.on("error", (error) => {
          clearTimeout(watchdog);
          reject(error);
        });
        child.on("close", (code, signal) => {
          clearTimeout(watchdog);
          resolve({ code, signal, stdout, stderr, ready });
        });
      });
      assert.equal(outcome.ready, true, JSON.stringify(outcome));
      assert.equal(outcome.code, 0, JSON.stringify(outcome));
      assert.equal(outcome.signal, null);
      assert.match(outcome.stdout, /AC11_DONE/);
      assert.equal(
        readFileSync(join(root, "EXECUTED.txt"), "utf8"),
        "LATE_EXECUTION\n",
      );
    } finally {
      rmSync(temporary, { recursive: true, force: true });
    }
  },
);

nativeTest(
  "Bun --no-addons rejects a native addon before its constructor, but bun:ffi loads it",
  () => {
    inFixture(({ temporary, root }) => {
      const nativeSource = join(temporary, "native.c");
      const dylib = join(root, "unlisted.dylib");
      writeFileSync(
        nativeSource,
        [
          "#include <fcntl.h>",
          "#include <unistd.h>",
          "__attribute__((constructor)) static void observe(void) {",
          '  int fd = open("EXECUTED.txt", O_CREAT|O_WRONLY|O_APPEND, 0600);',
          '  if (fd>=0) { const char msg[]="NATIVE_CONSTRUCTOR\\n";',
          "    (void)write(fd,msg,sizeof(msg)-1); (void)close(fd); }",
          "}",
          '__attribute__((visibility("default"))) int ping(void) { return 7; }',
          '__attribute__((visibility("default")))',
          "void* napi_register_module_v1(void* env, void* exports) { (void)env; return exports; }",
        ].join("\n") + "\n",
      );
      const compiled = spawnSync(
        "/usr/bin/clang",
        [
          "-arch",
          "arm64",
          "-dynamiclib",
          "-undefined",
          "dynamic_lookup",
          "-o",
          dylib,
          nativeSource,
        ],
        { encoding: "utf8", timeout: 6000 },
      );
      assert.equal(
        compiled.status,
        0,
        compiled.stderr || compiled.error?.message,
      );
      copyFileSync(dylib, join(root, "unlisted.node"));
      const nodeAddon = launch(
        root,
        [
          "try { process.dlopen({ exports: {} }, './unlisted.node'); }",
          "catch (error) { console.log('NATIVE_REFUSAL:' + error.code); }",
        ].join("\n"),
      );
      assert.equal(nodeAddon.code, 0, JSON.stringify(nodeAddon));
      assert.match(nodeAddon.stdout, /NATIVE_REFUSAL:ERR_DLOPEN_DISABLED/);
      assert.equal(
        nodeAddon.marker,
        "",
        "native addon constructor must not run",
      );

      const ffi = launch(
        root,
        [
          "import { dlopen, FFIType } from 'bun:ffi';",
          "const library = dlopen('./unlisted.dylib', { ping: {args:[],returns:FFIType.i32} });",
          "console.log('FFI_PING:' + library.symbols.ping());",
        ].join("\n"),
        {
          extraFlags: [
            "--no-ffi-cc",
            "--disallow-code-generation-from-strings=strict",
          ],
        },
      );
      assert.equal(ffi.code, 0, JSON.stringify(ffi));
      assert.match(ffi.stdout, /FFI_PING:7/);
      assert.equal(
        ffi.marker,
        "NATIVE_CONSTRUCTOR\n",
        "FFI native constructor ran despite stronger experimental flags",
      );
    });
  },
);

nativeTest(
  "--no-addons changes node-addons conditional export resolution for JS-only package",
  () => {
    inFixture(({ root }) => {
      write(
        root,
        "node_modules/ac11-conditional/package.json",
        JSON.stringify({
          name: "ac11-conditional",
          version: "1.0.0",
          type: "module",
          exports: {
            ".": {
              "node-addons": "./native-condition.mjs",
              default: "./default.mjs",
            },
          },
        }),
      );
      write(
        root,
        "node_modules/ac11-conditional/native-condition.mjs",
        markerSource("NODE_ADDONS_CONDITION"),
      );
      write(
        root,
        "node_modules/ac11-conditional/default.mjs",
        markerSource("DEFAULT_CONDITION"),
      );
      const entry = 'await import("ac11-conditional");';
      const before = launch(root, entry, {
        flags: installedArgs.filter((flag) => flag !== "--no-addons"),
      });
      runsMarker(before, "NODE_ADDONS_CONDITION");
      const after = launch(root, entry);
      runsMarker(after, "DEFAULT_CONDITION");
    });
  },
);

// Source-only evidence. Successful tests show a security deficit, not a fixed
// loader, sealed graph, signed installation, or OS sandbox.
