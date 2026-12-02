/**
 * Refusing I/O probe, loaded with `bun --preload` before a fixture (GH-491 spec
 * §3 criterion 2). The probe replaces the enumerated, patchable network,
 * Worker, child-process and file-write entry points with throwing recorders.
 * At exit, `GH491_PROBE <json>` reports counts, covered entries and enumerated
 * entries that could not be replaced. `probe_self_check.ts` verifies selected
 * call forms, and coverage assertions detect loss of required hooks. This is
 * evidence for the enumerated hooks, not a general I/O restriction.
 */
const counts = new Map<string, number>();
const covers: string[] = [];
/** Entry points that exist but cannot be replaced on this Bun; reported, not hidden. */
const uncovered: string[] = [];

function refuse(label: string): never {
  counts.set(label, (counts.get(label) ?? 0) + 1);
  throw new Error(`GH491 probe: ${label} refused`);
}

function patch(target: object, key: string, label: string): void {
  const descriptor = Object.getOwnPropertyDescriptor(target, key);
  if (descriptor === undefined) {
    // Inherited (prototype) members are replaced on the object itself.
    if (!(key in target)) return;
  }
  const refused = function refused(): never {
    return refuse(label);
  };
  if (descriptor === undefined || descriptor.configurable) {
    Object.defineProperty(target, key, {
      configurable: true,
      enumerable: true,
      writable: true,
      value: refused,
    });
  } else if (descriptor.writable) {
    (target as Record<string, unknown>)[key] = refused;
  } else {
    uncovered.push(label);
    return;
  }
  covers.push(label);
}

function patchAll(target: object, prefix: string, keys: string[]): void {
  for (const key of keys) patch(target, key, `${prefix}.${key}`);
}

// Bun's `require` returns the mutable module object; a later ESM named import
// of the same builtin observes these replacements (probe_self_check.ts).
const builtin = (name: string): object => require(name) as object;

patch(globalThis, "fetch", "fetch");
patch(globalThis, "Worker", "Worker");
patch(globalThis, "WebSocket", "WebSocket");
patchAll(Bun, "Bun", [
  "connect",
  "listen",
  "serve",
  "udpSocket",
  "spawn",
  "spawnSync",
  "write",
]);

const net = builtin("node:net");
patchAll(net, "net", ["connect", "createConnection"]);
const socketPrototype = (net as { Socket?: { prototype?: object } }).Socket
  ?.prototype;
if (socketPrototype) patch(socketPrototype, "connect", "net.Socket.connect");
patchAll(builtin("node:tls"), "tls", ["connect"]);
patchAll(builtin("node:http"), "http", ["request", "get"]);
patchAll(builtin("node:https"), "https", ["request", "get"]);
patchAll(builtin("node:dgram"), "dgram", ["createSocket"]);
patchAll(builtin("node:child_process"), "child_process", [
  "spawn",
  "exec",
  "execFile",
  "fork",
  "spawnSync",
  "execSync",
  "execFileSync",
]);
patchAll(builtin("node:worker_threads"), "worker_threads", ["Worker"]);
patchAll(builtin("node:fs"), "fs", [
  "writeFile",
  "writeFileSync",
  "appendFile",
  "appendFileSync",
  "createWriteStream",
  "mkdir",
  "mkdirSync",
  "rm",
  "rmSync",
  "unlink",
  "unlinkSync",
  "rename",
  "renameSync",
  "copyFile",
  "copyFileSync",
]);
patchAll(builtin("node:fs/promises"), "fs/promises", [
  "writeFile",
  "appendFile",
  "mkdir",
  "rm",
  "unlink",
  "rename",
  "copyFile",
]);

process.on("exit", () => {
  process.stdout.write(
    `GH491_PROBE ${JSON.stringify({ counts: Object.fromEntries(counts), covers, uncovered })}\n`,
  );
});
