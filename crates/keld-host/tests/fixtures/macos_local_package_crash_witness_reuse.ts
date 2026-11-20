/** Exercise the real Bun witness writer, including its atomic final-file rename. */
import { readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import { crashReadyWitness } from "./macos_local_package_crash_witness.ts";

const directory = process.argv[2];
const nonce = process.argv[3];

if (!directory || !/^[0-9a-f]{64}$/.test(nonce ?? "")) {
  throw new Error("expected isolated Ready directory and 64-byte-hex nonce");
}

// Simulate two completed Ready generations with the same PID. The real writer
// uses a new .partial file and renames it over the old final witness.
const session = {
  onLifecycleEvent(listener: (event: "ready" | "last-window-closed") => void) {
    queueMicrotask(() => listener("ready"));
    return () => {};
  },
  onEnd(_listener: (error: Error) => void) {
    return () => {};
  },
};
const reply = { message: "keld", count: 1 };
const final = join(directory, `${process.pid}.json`);

await crashReadyWitness(session, directory, nonce)(reply);
const first = await stat(final);
await crashReadyWitness(session, directory, nonce)(reply);
const second = await stat(final);
const actual = JSON.parse(await readFile(final, "utf8"));

if (first.ino === second.ino ||
    JSON.stringify(actual) !== JSON.stringify({
      nonce, pid: process.pid, ready: true, echo: reply,
    })) {
  throw new Error("Bun witness writer failed atomic same-PID replacement");
}
console.log(JSON.stringify({ pid: process.pid, first_inode: first.ino,
  second_inode: second.ino, replaced: true }));
