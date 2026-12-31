/**
 * Main-role Electron `process.*` facts — the GH-570 source owner, with the
 * installed extension in
 * docs/specs/gh1404-macos-local-app-packaging/design.md §4.5.
 *
 * Values Electron v44.4.5 defines in its main process and Keld can state
 * truthfully from the Bun role alone:
 *
 * - `type` is `"browser"` (`docs/api/process.md`: "`browser` - The main
 *   process").
 * - `defaultApp` is `true`. The Host runs `bun … run <entry> …user`, so
 *   `process.argv` is `[bun, entry, ...user]`: the shape of `electron .`, for
 *   which Electron's `default_app/main.ts` defines `defaultApp = true` "even if
 *   the app is packaged". Keeping Bun's argv and declaring the shape (spec
 *   Option A) makes `argv.slice(defaultApp ? 2 : 1)` the user argument list.
 * - `versions.electron` is the Keld shim constant, never an Electron release.
 *
 * Never defined here: `mas`, `windowsStore`, `sandboxed`, `contextIsolated` and
 * `isMainFrame` (Electron leaves them `undefined` in the main process; `false`
 * would be a lie). `resourcesPath` is supplied only from the closed Host
 * launch-facts record; this owner never derives a path from the role.
 *
 * Descriptors are Electron's: enumerable and non-writable. Only `defaultApp` is
 * non-configurable (`default_app/main.ts:92-96`); `SetReadOnly` in
 * `node_bindings.cc` leaves the others configurable, so an application test can
 * redefine them after it imports the facade; a value it changes before that is a
 * conflict. This module
 * imports nothing from kipc or the facade, so a Host-selected preload (spec T2)
 * can install the facts before the app entry evaluates; the facade import that
 * follows finds identical descriptors and writes nothing.
 */

/** Reported `process.versions.electron`: the `@keld/electron` package version, not an Electron release. */
export const ELECTRON_VERSION_SHIM = "0.0.1";

/** Electron's `process.type` in the main process. */
export const MAIN_PROCESS_TYPE = "browser";

/** The `process`-shaped object the installer writes to; `process` satisfies it. */
export interface ProcessFactsTarget {
  readonly versions: object;
}

/** Optional data supplied by the closed Host launch-facts owner. */
export interface MainRoleProcessFacts {
  readonly resourcesPath?: string;
}

type FactValue = string | boolean;

interface Fact {
  /** Object that carries the property: the target or its `versions`. */
  readonly owner: object;
  /** Dotted name for diagnostics, for example `process.versions.electron`. */
  readonly label: string;
  readonly name: string;
  readonly value: FactValue;
  readonly configurable: boolean;
}

interface Plan {
  readonly fact: Fact;
  /** `false` when the fact is already in place. */
  readonly write: boolean;
}

/** True when `fact` reads as in Electron. A stricter descriptor is accepted. */
function isInstalled(existing: PropertyDescriptor, fact: Fact): boolean {
  return (
    existing.value === fact.value &&
    existing.writable === false &&
    existing.enumerable === true &&
    (existing.configurable === false || fact.configurable)
  );
}

function show(existing: PropertyDescriptor): string {
  if (!("value" in existing)) return "an accessor";
  const { value } = existing;
  // String() would run code of an application object.
  if (typeof value === "function" || (typeof value === "object" && value))
    return `an application ${typeof value}`;
  return typeof value === "string" ? JSON.stringify(value) : String(value);
}

const FIX =
  "Remove that definition: @keld/electron's process-facts module is the only installer of main-role process.* facts, and a Host preload must import it instead of defining its own.";

/**
 * Decides whether `fact` must be written, is already in place, or belongs to a
 * second owner. Writes nothing, so a conflict on the last fact cannot leave the
 * first ones installed.
 */
function plan(fact: Fact): Plan {
  const existing = Object.getOwnPropertyDescriptor(fact.owner, fact.name);
  if (existing === undefined) {
    if (!Object.isExtensible(fact.owner))
      throw new Error(
        `KELD-COMPAT-014: ${fact.label} is absent but its owner is not extensible. Fix: keep the process fact owner extensible until the Keld preload installs its facts.`,
      );
    return { fact, write: true };
  }
  const sameValue = "value" in existing && existing.value === fact.value;
  if (!sameValue) {
    throw new Error(
      `KELD-COMPAT-014: ${fact.label} is already ${show(existing)}; a second owner defined it before @keld/electron. ${FIX}`,
    );
  }
  const write = !isInstalled(existing, fact);
  const configurable = existing.configurable === true;
  if (write && !configurable && existing.enumerable !== true) {
    throw new Error(
      `KELD-COMPAT-014: ${fact.label} is already ${show(existing)} but cannot change to Electron's read-only enumerable fact. ${FIX}`,
    );
  }
  // A property that is not configurable can still become read-only.
  return {
    fact: { ...fact, configurable: fact.configurable && configurable },
    write,
  };
}

/**
 * Installs `type`, `defaultApp` and `versions.electron` on `target` (default:
 * this process) with Electron's read-only descriptors.
 *
 * Idempotent: a repeat call, or the facade import after a preload already
 * installed the facts, writes nothing. A same-value definition that can still
 * become read-only and enumerable is adopted.
 *
 * @throws Error `KELD-COMPAT-014` when a fact has a conflicting definition,
 * cannot be frozen, or is absent on a non-extensible owner. A preflight
 * refusal writes nothing.
 */
export function installMainProcessFacts(
  target: ProcessFactsTarget = process,
  supplied: MainRoleProcessFacts = {},
): void {
  const facts: Fact[] = [
    {
      owner: target,
      label: "process.type",
      name: "type",
      value: MAIN_PROCESS_TYPE,
      configurable: true,
    },
    {
      owner: target,
      label: "process.defaultApp",
      name: "defaultApp",
      value: true,
      configurable: false,
    },
    {
      owner: target.versions,
      label: "process.versions.electron",
      name: "electron",
      value: ELECTRON_VERSION_SHIM,
      configurable: true,
    },
  ];
  if (supplied.resourcesPath !== undefined) {
    facts.push({
      owner: target,
      label: "process.resourcesPath",
      name: "resourcesPath",
      value: supplied.resourcesPath,
      configurable: true,
    });
  }
  const plans = facts.map(plan);
  for (const { fact, write } of plans) {
    if (write) {
      Object.defineProperty(fact.owner, fact.name, {
        value: fact.value,
        writable: false,
        enumerable: true,
        configurable: fact.configurable,
      });
    }
  }
}
