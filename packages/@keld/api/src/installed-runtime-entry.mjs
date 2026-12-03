/**
 * Candidate installed original-graph bootstrap exercised by SDK fixtures.
 *
 * The fixtures stage exact bytes at the app root and supply the fixed entry
 * selector. This tests the SDK-side startup contract; it does not establish
 * that a shipping Pack emits this template or that Host/Guardian authenticate
 * and select it. Those are separate native integration requirements.
 */
import { basename, dirname, isAbsolute, join } from "node:path";
import { realpathSync, statSync } from "node:fs";
// Use fixed relative SDK provider paths in the staged graph. A package
// self-name or app-root exports map cannot redirect these specifiers. Native
// admission must separately verify the providers at those paths.
import { bootHostSelectedEntry } from "./node_modules/@keld/api/app.js";
import {
  linkError,
  runtimeProcessFactsSelected,
} from "./node_modules/@keld/kipc/transport.js";

const selectedMain = process.argv[1];
const selectedEntry = process.argv[2];
// Require the launch selector before filesystem reads. This argv shape
// check is not native authority: signing, graph custody and the authenticated
// app-link must be established independently.
const shapeError =
  !import.meta.main || !runtimeProcessFactsSelected
    ? "not-main"
    : process.argv.length !== 3
      ? "unexpected-argv-arity"
      : typeof selectedMain !== "string" ||
          !isAbsolute(selectedMain) ||
          basename(selectedMain) !== "keld-installed-runtime-entry.mjs"
        ? "unexpected-main-path"
        : typeof selectedEntry !== "string" || !isAbsolute(selectedEntry)
          ? "nonabsolute-entry"
          : undefined;
if (shapeError) {
  throw linkError(
    "KELD-IPC-005",
    `Installed original entry must be one Host-admitted app-root member (${shapeError}).`,
  );
}

// Reject lexical traversal in the supplied original pathname. A shipping
// Host must separately validate entry membership from retained, no-follow
// boot and graph files before starting the role.
if (
  selectedEntry.split(/[\\/]/).some((part) => part === "." || part === "..")
) {
  throw linkError(
    "KELD-IPC-005",
    "Host-selected original entry contains a traversal component.",
  );
}

// Bun's Windows 8.3 short names and macOS /var vs /private/var aliases can
// describe the SAME physical directory using different lexical prefixes.
// Resolve both paths, then require that the original entry's physical parent
// chain includes the bootstrap directory inode. This preserves
// symlink-escape refusal without relying on path spelling.
let canonicalRoot;
let canonicalEntry;
try {
  canonicalRoot = dirname(realpathSync(selectedMain));
  canonicalEntry = realpathSync(selectedEntry);
} catch {
  throw linkError("KELD-IPC-005", "Host-admitted entry cannot be resolved.");
}
let withinRoot = false;
try {
  const rootIdentity = statSync(canonicalRoot, { bigint: true });
  const targetIdentity = statSync(canonicalEntry, { bigint: true });
  const mainIdentity = statSync(selectedMain, { bigint: true });
  if (!targetIdentity.isFile() || rootIdentity.ino === 0n) {
    throw new Error("filesystem cannot establish an original entry identity");
  }
  if (
    targetIdentity.dev === mainIdentity.dev &&
    targetIdentity.ino === mainIdentity.ino
  ) {
    throw new Error("original entry cannot be the runtime bootstrap itself");
  }
  let ancestor = dirname(canonicalEntry);
  for (let depth = 0; depth < 64; depth++) {
    const identity = statSync(ancestor, { bigint: true });
    if (
      identity.ino !== 0n &&
      identity.dev === rootIdentity.dev &&
      identity.ino === rootIdentity.ino
    ) {
      withinRoot = true;
      break;
    }
    const next = dirname(ancestor);
    if (next === ancestor) break;
    ancestor = next;
  }
} catch {
  // Any unsupported or ambiguous filesystem identity is a refusal, not a
  // reason to fall back to lexical checks or an unverified import.
}
if (!withinRoot) {
  throw linkError(
    "KELD-IPC-005",
    "Host-selected original entry is outside its app root.",
  );
}

// The installed-startup fixtures replace both template markers with the
// same relative entry path. Require the supplied argv path to identify that
// literal target before importing it. A shipping integration must separately
// generate and verify the exact bootstrap bytes from its admitted descriptor.
let fixedOriginal;
try {
  fixedOriginal = realpathSync(join(canonicalRoot, "__KELD_SELECTED_ENTRY__"));
  const selected = statSync(canonicalEntry, { bigint: true });
  const fixed = statSync(fixedOriginal, { bigint: true });
  if (
    !fixed.isFile() ||
    selected.ino === 0n ||
    fixed.ino !== selected.ino ||
    fixed.dev !== selected.dev
  ) {
    throw new Error("compiled original and Host argument identities disagree");
  }
} catch {
  throw linkError(
    "KELD-IPC-005",
    "Selected original does not match sealed bootstrap.",
  );
}

// This import MUST remain a literal specifier in the generated app-root
// source. On Windows Bun 1.4.4 a variable import creates a second isolated
// SDK instance, even when both forms resolve to the same physical file.
// The original is evaluated only after authentic Init ACK and subscriptions.
await bootHostSelectedEntry(() => import("./__KELD_SELECTED_ENTRY__"));
