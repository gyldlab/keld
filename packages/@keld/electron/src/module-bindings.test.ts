/**
 * GH-565 (F06-T8): link-time named bindings of the Electron v44.4.5 main-process modules
 * draw.io's main imports (`src/main/electron.js:5-6` at 2edf9fb9).
 *
 * Corpus `electron-main-bindings-v1` (`crates/keld-compat/fixtures/main-bindings-corpus/`)
 * maps one cell per binding to one exact case name below. Each cell case spawns a Bun
 * child that evaluates a one-line module importing that binding by name from `./index.ts`
 * (an isolated temp file, `file://` specifier), so the oracle is Bun's own ESM linker: a
 * missing export is `SyntaxError: Export named '<name>' not found in module '…'.`, exit 1
 * (Bun 1.4.4, measured 2026-10-31); a deliberately absent sentinel proves it live.
 * The approved GH-466/GH-480 composition also exports ipcMain and MenuItem. These
 * interface checks do not qualify native menu installation or interaction.
 *
 * The remaining cases hold the spec's other criteria
 * (`docs/specs/gh565-link-time-electron-bindings/contract.md` §3): default-export parity, zero
 * Host traffic while every member is touched (`fixtures/bindings_no_link.ts`), and the
 * typed `KELD-COMPAT-013` refusal of unimplemented members with their documented return
 * kind. GH-478's async dialogs and GH-564's sync Message reject invalid arity before Host traffic;
 * their option, parent and native behavior remain covered by their owning tests.
 * GH-480's two implemented Menu statics reject missing bounded input with the
 * registry-owned KELD-COMPAT-052 before Host traffic. Its items getter adds one
 * independently named prototype reach to the no-link census.
 * `ORACLE` below is this file's own copy of the spec §4.3 table, transcribed from the
 * pinned pages' member headings and `Returns Promise<…>` lines and from the owning
 * tickets' `Electron members covered` lines; it is independent of the implementation's
 * table in `unsupported-bindings.ts`.
 */
import { describe, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import * as electron from "./index";
import {
  isUnsupportedMemberError,
  type TrackingIssue,
  type UnsupportedKind,
} from "./index";

/** The facade entry Electron code imports, as a specifier any directory can resolve. */
const INDEX_URL = pathToFileURL(join(import.meta.dir, "index.ts")).href;
const fixtures = join(import.meta.dir, "..", "fixtures");

/** Kill switch only: a linked or refused import settles far below this. */
const PROBE_KILL_MS = 10_000;

/** draw.io's import statement, `src/main/electron.js:5-6` at 2edf9fb9, in source order. */
const DRAWIO_IMPORT = [
  "Menu",
  "shell",
  "dialog",
  "session",
  "screen",
  "ClipboardItem",
  "clipboard",
  "nativeImage",
  "nativeTheme",
  "ipcMain",
  "app",
  "BrowserWindow",
] as const;

/** Both approved source slices are composed: the original twelve-name statement links. */
const LINKED_HERE = DRAWIO_IMPORT;
/** The existing installed-alias ABI also includes GH-480's MenuItem binding. */
const ROOT_BINDINGS = [...DRAWIO_IMPORT, "MenuItem"] as const;

/** GH-478 async and GH-564 sync methods validate arguments before their broker paths. */
const IMPLEMENTED_DIALOG_MEMBERS = new Set([
  "showOpenDialog",
  "showSaveDialog",
  "showMessageBox",
  "showMessageBoxSync",
]);

const IS_MACOS = process.platform === "darwin";
const IS_LINUX = process.platform === "linux";
const IS_WINDOWS = process.platform === "win32";

type MemberKind =
  "method" | "promise" | "property" | "writableProperty" | "undefined";

interface BindingOracle {
  /** Corpus operation prefix (`<prefix>.binding.named-import`). */
  readonly prefix: string;
  readonly name: (typeof DRAWIO_IMPORT)[number];
  readonly typeof: "object" | "function";
  /** Where the documented members live: the binding itself, or a class prototype. */
  readonly target: "own" | "prototype";
  /** Whether `new Binding({})` constructs (`ClipboardItem`) or refuses naming a ticket. */
  readonly construct?: { readonly refuses: `GH-${number}` | false };
  /** member → [documented kind, owning issue], from the pinned page and the ticket texts. */
  readonly members: Readonly<
    Record<string, readonly [MemberKind, `GH-${number}`]>
  >;
  readonly prototypeMembers?: Readonly<
    Record<string, readonly [MemberKind, `GH-${number}`]>
  >;
}

const ORACLE: readonly BindingOracle[] = [
  {
    // menu.md: `new Menu()` l.21; statics l.29-71. GH-480 covers buildFromTemplate and
    // setApplicationMenu; GH-556 covers Menu.constructor and getApplicationMenu;
    // sendActionToFirstResponder is "Not yet specified" on #476.
    prefix: "menu",
    name: "Menu",
    typeof: "function",
    target: "own",
    construct: { refuses: "GH-556" },
    members: {
      buildFromTemplate: ["method", "GH-480"],
      setApplicationMenu: ["method", "GH-480"],
      getApplicationMenu: ["method", "GH-556"],
      sendActionToFirstResponder: [IS_MACOS ? "method" : "undefined", "GH-476"],
    },
    prototypeMembers: { items: ["property", "GH-480"] },
  },
  {
    // shell.md l.24-111: openPath, openExternal and trashItem return Promise. GH-479 covers
    // the five portable members; the Windows shortcut pair is a GH-482 scoreboard row.
    prefix: "shell",
    name: "shell",
    typeof: "object",
    target: "own",
    members: {
      showItemInFolder: ["method", "GH-479"],
      openPath: ["promise", "GH-479"],
      openExternal: ["promise", "GH-479"],
      trashItem: ["promise", "GH-479"],
      beep: ["method", "GH-479"],
      ...(IS_WINDOWS
        ? {
            writeShortcutLink: ["method", "GH-482"] as const,
            readShortcutLink: ["method", "GH-482"] as const,
          }
        : {}),
    },
  },
  {
    // dialog.md l.19-429: the three async dialogs and showCertificateTrustDialog return
    // Promise. GH-478 covers the async trio, GH-564 showMessageBoxSync, GH-561 the rest.
    prefix: "dialog",
    name: "dialog",
    typeof: "object",
    target: "own",
    members: {
      showOpenDialogSync: ["method", "GH-561"],
      showOpenDialog: ["promise", "GH-478"],
      showSaveDialogSync: ["method", "GH-561"],
      showSaveDialog: ["promise", "GH-478"],
      showMessageBoxSync: ["method", "GH-564"],
      showMessageBox: ["promise", "GH-478"],
      showErrorBox: ["method", "GH-561"],
      showCertificateTrustDialog: ["promise", "GH-561"],
    },
  },
  {
    // session.md l.26-67: two factories (GH-474, one Session = the KEL-135 profile) and
    // the defaultSession property (GH-553 owns the object and its webRequest lane rules).
    prefix: "session",
    name: "session",
    typeof: "object",
    target: "own",
    members: {
      fromPartition: ["method", "GH-474"],
      fromPath: ["method", "GH-474"],
      defaultSession: ["property", "GH-553"],
    },
  },
  {
    // screen.md l.73-178: three events and nine methods, none returning Promise. GH-481
    // covers the two draw.io getters; GH-558 covers the rest and the display events.
    prefix: "screen",
    name: "screen",
    typeof: "object",
    target: "own",
    members: {
      getCursorScreenPoint: ["method", "GH-558"],
      getPrimaryDisplay: ["method", "GH-481"],
      getAllDisplays: ["method", "GH-481"],
      getDisplayNearestPoint: ["method", "GH-558"],
      getDisplayMatching: ["method", "GH-558"],
      ...(!IS_MACOS
        ? {
            screenToDipPoint: ["method", "GH-558"] as const,
            dipToScreenPoint: ["method", "GH-558"] as const,
          }
        : {}),
      ...(IS_WINDOWS
        ? {
            screenToDipRect: ["method", "GH-558"] as const,
            dipToScreenRect: ["method", "GH-558"] as const,
          }
        : {}),
      on: ["method", "GH-558"],
      once: ["method", "GH-558"],
      off: ["method", "GH-558"],
      addListener: ["method", "GH-558"],
      removeListener: ["method", "GH-558"],
      removeAllListeners: ["method", "GH-558"],
    },
  },
  {
    // clipboard-item.md l.25-163: `new ClipboardItem(items)` takes a MIME-keyed record;
    // `types` is a read-only property and `getType` returns Promise. GH-559 covers both.
    prefix: "clipboard-item",
    name: "ClipboardItem",
    typeof: "function",
    target: "prototype",
    construct: { refuses: false },
    members: {
      types: ["property", "GH-559"],
      getType: ["promise", "GH-559"],
    },
  },
  {
    // clipboard.md l.96-218 (W3C promise shape): every method but clear returns Promise;
    // selection is a Linux read-only property. GH-559 covers draw.io's three members; the
    // rest are "Not yet specified" on #476.
    prefix: "clipboard",
    name: "clipboard",
    typeof: "object",
    target: "own",
    members: {
      readText: ["promise", "GH-559"],
      writeText: ["promise", "GH-559"],
      read: ["promise", "GH-476"],
      write: ["promise", "GH-559"],
      has: ["promise", "GH-476"],
      clear: ["method", "GH-476"],
      ...(IS_LINUX ? { selection: ["property", "GH-476"] as const } : {}),
    },
  },
  {
    // native-image.md l.131-251: eight module methods; only createThumbnailFromPath returns
    // Promise. GH-559 covers createFromDataURL; the rest are "Not yet specified" on #476.
    prefix: "native-image",
    name: "nativeImage",
    typeof: "object",
    target: "own",
    members: {
      createEmpty: ["method", "GH-476"],
      ...(!IS_LINUX
        ? { createThumbnailFromPath: ["promise", "GH-476"] as const }
        : {}),
      createFromPath: ["method", "GH-476"],
      createFromBitmap: ["method", "GH-476"],
      createFromBuffer: ["method", "GH-476"],
      createFromDataURL: ["method", "GH-559"],
      createFromNamedImage: ["method", "GH-476"],
      createMenuSymbol: ["method", "GH-476"],
    },
  },
  {
    // native-theme.md l.11-88: the `updated` event, themeSource (writable) and seven
    // read-only properties. GH-481 covers shouldUseDarkColors; GH-558 covers the rest.
    prefix: "native-theme",
    name: "nativeTheme",
    typeof: "object",
    target: "own",
    members: {
      shouldUseDarkColors: ["property", "GH-481"],
      themeSource: ["writableProperty", "GH-558"],
      shouldUseHighContrastColors: ["property", "GH-558"],
      shouldUseDarkColorsForSystemIntegratedUI: ["property", "GH-558"],
      shouldUseInvertedColorScheme: ["property", "GH-558"],
      inForcedColorsMode: ["property", "GH-558"],
      prefersReducedTransparency: ["property", "GH-558"],
      ...(IS_MACOS
        ? { shouldDifferentiateWithoutColor: ["property", "GH-558"] as const }
        : {}),
      on: ["method", "GH-558"],
      once: ["method", "GH-558"],
      off: ["method", "GH-558"],
      addListener: ["method", "GH-558"],
      removeListener: ["method", "GH-558"],
      removeAllListeners: ["method", "GH-558"],
    },
  },
];

interface ProbeResult {
  code: number | null;
  stdout: string;
  stderr: string;
}

/**
 * Evaluates `import { <names> } from "<index.ts>"` in a fresh Bun process and prints the
 * `typeof` of every binding. The module graph is the child's own, so a missing export is
 * observed as Bun's link-time SyntaxError and never as a cached namespace lookup.
 */
function linkProbe(names: readonly string[]): ProbeResult {
  const dir = mkdtempSync(join(tmpdir(), "gh565-link-"));
  try {
    const probe = join(dir, "probe.ts");
    const typeofs = names.map((name) => `typeof ${name}`).join(", ");
    writeFileSync(
      probe,
      `import { ${names.join(", ")} } from ${JSON.stringify(INDEX_URL)};\n` +
        `console.log(JSON.stringify([${typeofs}]));\n`,
    );
    const child = Bun.spawnSync({
      cmd: [process.execPath, probe],
      cwd: dir,
      env: process.env,
      stdout: "pipe",
      stderr: "pipe",
      timeout: PROBE_KILL_MS,
    });
    return {
      code: child.exitCode,
      stdout: child.stdout.toString(),
      stderr: child.stderr.toString(),
    };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** Bun's exact link failure for one missing named export of the facade entry. */
function exportNotFound(name: string): RegExp {
  return new RegExp(
    `SyntaxError: Export named '${name}' not found in module '[^']*index\\.ts'\\.`,
  );
}

/** `target[name]`, read the way an app reads it (inherited members included). */
function member(target: unknown, name: string): unknown {
  if (
    (typeof target !== "object" && typeof target !== "function") ||
    target === null
  ) {
    return undefined;
  }
  return Reflect.get(target, name);
}

/** The object whose own property names are the binding's documented members. */
function memberTarget(oracle: BindingOracle): object {
  const binding = member(electron, oracle.name) as object;
  return oracle.target === "prototype"
    ? (Reflect.get(binding, "prototype") as object)
    : binding;
}

/** The receiver a member is read from or called on: an instance for prototype members. */
function receiver(oracle: BindingOracle): object {
  const binding = member(electron, oracle.name);
  return oracle.target === "prototype"
    ? (Reflect.construct(binding as new (items: object) => object, [
        { "text/plain": "x" },
      ]) as object)
    : (binding as object);
}

/** Runs `fn` and returns what it threw; failing the case when it returns normally. */
function thrownBy(fn: () => unknown): unknown {
  try {
    fn();
  } catch (error) {
    return error;
  }
  throw new Error("expected a throw, got a normal return");
}

/** Awaits a rejection and returns its reason; failing the case when the Promise settles. */
async function rejectionOf(promise: Promise<unknown>): Promise<unknown> {
  try {
    await promise;
  } catch (error) {
    return error;
  }
  throw new Error("expected a rejection, got a settled Promise");
}

interface ExpectedRefusal {
  kind: UnsupportedKind;
  member: string;
  ticket: `GH-${number}`;
}

/** The whole `KELD-COMPAT-013` contract on one caught value (spec §3 AC5-AC6). */
function expectRefusal(caught: unknown, expected: ExpectedRefusal): void {
  expect(isUnsupportedMemberError(caught)).toBe(true);
  if (!isUnsupportedMemberError(caught)) return;
  expect(caught).toBeInstanceOf(electron.UnsupportedMemberError);
  expect(caught.name).toBe("UnsupportedMemberError");
  expect(caught.code).toBe("KELD-COMPAT-013");
  expect(caught.kind).toBe(expected.kind);
  expect(caught.member).toBe(expected.member);
  expect(caught.ticket).toBe(expected.ticket);
  const subject =
    expected.kind === "constructor"
      ? `new electron.${expected.member}()`
      : expected.kind === "property"
        ? `electron.${expected.member} `
        : `electron.${expected.member}()`;
  expect(caught.message.startsWith(`KELD-COMPAT-013: ${subject}`)).toBe(true);
  expect(caught.message).toContain(
    `tracked on gyldlab/keld#${expected.ticket.slice(3)}.`,
  );
}

describe("link (electron-main-bindings-v1 cells)", () => {
  for (const oracle of ORACLE) {
    const article = oracle.typeof === "object" ? "an object" : "a function";
    test(`${oracle.prefix}.binding.named-import: a Bun child importing { ${oracle.name} } by name from the facade links and evaluates to ${article}, and the default export carries the same binding`, () => {
      const result = linkProbe([oracle.name]);
      expect(result.stderr).toBe("");
      expect(result.code).toBe(0);
      expect(JSON.parse(result.stdout)).toEqual([oracle.typeof]);
      const named = member(electron, oracle.name);
      expect(typeof named).toBe(oracle.typeof);
      expect(member(electron.default, oracle.name)).toBe(named);
    });
  }

  test("draw.io's full twelve-name import statement (electron.js:5-6), including ipcMain, links in one module graph", () => {
    const result = linkProbe(LINKED_HERE);
    expect(result.stderr).toBe("");
    expect(result.code).toBe(0);
    expect(JSON.parse(result.stdout)).toEqual([
      "function",
      "object",
      "object",
      "object",
      "object",
      "function",
      "object",
      "object",
      "object",
      "object",
      "object",
      "function",
    ]);
  });

  test("GH480 MenuItem links as a function with named/default identity, without claiming native menu acceptance", () => {
    const result = linkProbe(["MenuItem"]);
    expect(result.code).toBe(0);
    expect(result.stderr).toBe("");
    expect(JSON.parse(result.stdout)).toEqual(["function"]);
    expect(typeof member(electron, "MenuItem")).toBe("function");
    expect(member(electron.default, "MenuItem")).toBe(
      member(electron, "MenuItem"),
    );
  });

  test("negative control: a genuinely absent binding fails Bun linking with SyntaxError", () => {
    const absent = "__gh565_missing_binding__";
    const result = linkProbe([absent]);
    expect(result.code).toBe(1);
    expect(result.stdout).toBe("");
    expect(result.stderr).toMatch(exportNotFound(absent));
    expect(member(electron, absent)).toBeUndefined();
    expect(member(electron.default, absent)).toBeUndefined();
  });

  test("the default export carries all thirteen approved root ABI bindings, including ipcMain and MenuItem", () => {
    for (const name of ROOT_BINDINGS) {
      const named = member(electron, name);
      expect(named).toBeDefined();
      expect(member(electron.default, name)).toBe(named);
    }
  });
});

describe("module evaluation and refusals open no app link", () => {
  test("touching every member of the nine bindings calls LifecycleLink.connect zero times", () => {
    let touched = 0;
    let threw = 0;
    let rejected = 0;
    for (const oracle of ORACLE) {
      for (const [name, [kind]] of [
        ...Object.entries(oracle.members),
        ...Object.entries(oracle.prototypeMembers ?? {}),
      ]) {
        touched += 1;
        if (
          kind === "promise" &&
          !(oracle.name === "dialog" && IMPLEMENTED_DIALOG_MEMBERS.has(name))
        )
          rejected += 1;
        else if (kind !== "undefined") threw += 1;
        if (kind === "writableProperty") {
          touched += 1;
          threw += 1;
        }
      }
      if (oracle.construct) {
        touched += 1;
        if (oracle.construct.refuses !== false) threw += 1;
      }
    }
    const child = Bun.spawnSync({
      cmd: [process.execPath, "./bindings_no_link.ts"],
      cwd: fixtures,
      env: { ...process.env, KELD_APP_LINK: `1#${"ab".repeat(32)}` },
      stdout: "pipe",
      stderr: "pipe",
      timeout: PROBE_KILL_MS,
    });
    expect(child.stderr.toString()).toBe("");
    expect(child.exitCode).toBe(0);
    expect(child.stdout.toString()).toBe(
      `GH565_NO_LINK connect=0 touched=${touched} threw=${threw} rejected=${rejected}\n`,
    );
  });

  test("negative control: a Host connection before facade import is observed", () => {
    const child = Bun.spawnSync({
      cmd: [process.execPath, "./bindings_no_link.ts"],
      cwd: fixtures,
      env: {
        ...process.env,
        KELD_APP_LINK: `1#${"ab".repeat(32)}`,
        KELD_GH565_IMPORT_CONNECT_CONTROL: "1",
      },
      stdout: "pipe",
      stderr: "pipe",
      timeout: PROBE_KILL_MS,
    });
    expect(child.stderr.toString()).toBe("");
    expect(child.exitCode).toBe(1);
    expect(child.stdout.toString()).toContain("GH565_NO_LINK connect=1 ");
  });

  test("negative control: app.whenReady from a refusal path is observed", () => {
    const child = Bun.spawnSync({
      cmd: [process.execPath, "./bindings_no_link.ts"],
      cwd: fixtures,
      env: {
        ...process.env,
        KELD_APP_LINK: `1#${"ab".repeat(32)}`,
        KELD_GH565_REFUSAL_CONNECT_CONTROL: "1",
      },
      stdout: "pipe",
      stderr: "pipe",
      timeout: PROBE_KILL_MS,
    });
    expect(child.stderr.toString()).toBe("");
    expect(child.exitCode).toBe(1);
    expect(child.stdout.toString()).toContain("GH565_NO_LINK connect=1 ");
  });

  test("negative control: a deferred Host connection is observed after member Promises settle", () => {
    const child = Bun.spawnSync({
      cmd: [process.execPath, "./bindings_no_link.ts"],
      cwd: fixtures,
      env: {
        ...process.env,
        KELD_APP_LINK: `1#${"ab".repeat(32)}`,
        KELD_GH565_DEFERRED_CONNECT_CONTROL: "1",
      },
      stdout: "pipe",
      stderr: "pipe",
      timeout: PROBE_KILL_MS,
    });
    expect(child.stderr.toString()).toBe("");
    expect(child.exitCode).toBe(1);
    expect(child.stdout.toString()).toContain("GH565_NO_LINK connect=1 ");
  });
});

describe("unimplemented members refuse and implemented dialogs validate arity", () => {
  for (const oracle of ORACLE) {
    for (const [name, [kind, ticket]] of Object.entries(oracle.members)) {
      const path = `${oracle.name}.${name}`;
      if (oracle.name === "dialog" && IMPLEMENTED_DIALOG_MEMBERS.has(name)) {
        test(`${path}() rejects missing options before the real broker path`, () => {
          for (const root of [electron, electron.default]) {
            const self = member(root, "dialog");
            const fn = member(self, name);
            expect(typeof fn).toBe("function");
            expect((fn as { name: string }).name).toBe(name);
            const caught = thrownBy(() =>
              Reflect.apply(fn as (...args: unknown[]) => unknown, self, []),
            );
            expect(caught).toBeInstanceOf(TypeError);
            expect((caught as Error).message).toContain("KELD-COMPAT-010");
            expect(isUnsupportedMemberError(caught)).toBe(false);
          }
        });
        continue;
      }
      if (
        oracle.name === "Menu" &&
        (name === "buildFromTemplate" || name === "setApplicationMenu")
      ) {
        test(`${path}() rejects missing bounded input before native installation`, () => {
          for (const root of [electron, electron.default]) {
            const self = member(root, "Menu");
            const fn = member(self, name);
            expect(typeof fn).toBe("function");
            expect((fn as { name: string }).name).toBe(name);
            const caught = thrownBy(() =>
              Reflect.apply(fn as (...args: unknown[]) => unknown, self, []),
            );
            expect(caught).toBeInstanceOf(TypeError);
            expect((caught as Error).name).toBe("MenuTemplateError");
            expect((caught as { code: unknown }).code).toBe("KELD-COMPAT-052");
            expect((caught as Error).message).toContain(
              name === "buildFromTemplate"
                ? "menu template must be a plain array"
                : "Menu is not owned by this facade",
            );
            expect((caught as Error).message).toContain("Fix:");
            expect(isUnsupportedMemberError(caught)).toBe(false);
          }
        });
        continue;
      }
      switch (kind) {
        case "method":
          test(`${path}() throws the typed refusal naming ${ticket}`, () => {
            const self = receiver(oracle);
            const fn = member(self, name);
            expect(typeof fn).toBe("function");
            expect((fn as { name: string }).name).toBe(name);
            const caught = thrownBy(() =>
              Reflect.apply(fn as (...args: unknown[]) => unknown, self, []),
            );
            expectRefusal(caught, { kind: "method", member: path, ticket });
          });
          break;
        case "promise":
          test(`${path}() returns a Promise that rejects with the typed refusal naming ${ticket}`, async () => {
            const self = receiver(oracle);
            const fn = member(self, name);
            expect(typeof fn).toBe("function");
            const result = Reflect.apply(
              fn as (...args: unknown[]) => unknown,
              self,
              [],
            );
            expect(result).toBeInstanceOf(Promise);
            const caught = await rejectionOf(result as Promise<unknown>);
            expectRefusal(caught, { kind: "promise", member: path, ticket });
          });
          break;
        case "property":
          test(`reading ${path} throws the typed refusal naming ${ticket}`, () => {
            const self = receiver(oracle);
            const caught = thrownBy(() => Reflect.get(self, name));
            expectRefusal(caught, { kind: "property", member: path, ticket });
          });
          break;
        case "undefined":
          test(`${path} stays an own undefined member on this platform`, () => {
            const self = receiver(oracle);
            expect(Object.prototype.hasOwnProperty.call(self, name)).toBe(true);
            expect(Reflect.get(self, name)).toBeUndefined();
          });
          break;
        case "writableProperty":
          test(`reading and assigning ${path} both throw the typed refusal naming ${ticket}`, () => {
            const self = receiver(oracle);
            expectRefusal(
              thrownBy(() => Reflect.get(self, name)),
              {
                kind: "property",
                member: path,
                ticket,
              },
            );
            expectRefusal(
              thrownBy(() => Reflect.set(self, name, "dark")),
              {
                kind: "property",
                member: path,
                ticket,
              },
            );
          });
          break;
      }
    }
  }
});

describe("census: each binding exposes exactly the pinned page's members (spec §3 AC7)", () => {
  for (const oracle of ORACLE) {
    test(`${oracle.name} own members equal the §4.3 table and cannot be reassigned`, () => {
      const binding = member(electron, oracle.name) as object;
      const target = memberTarget(oracle);
      const incidental =
        oracle.target === "prototype"
          ? ["constructor"]
          : typeof binding === "function"
            ? ["length", "name", "prototype"]
            : [];
      const names = Object.getOwnPropertyNames(target).filter(
        (name) => !incidental.includes(name),
      );
      expect([...names].sort()).toEqual(Object.keys(oracle.members).sort());
      if (typeof binding !== "function") {
        expect(Object.isFrozen(binding)).toBe(true);
      }
    });
    if (oracle.prototypeMembers) {
      test(`${oracle.name} prototype members match the additional GH480 instance contract`, () => {
        const binding = member(electron, oracle.name) as object;
        const prototype = Reflect.get(binding, "prototype") as object;
        expect(
          Object.getOwnPropertyNames(prototype)
            .filter((name) => name !== "constructor")
            .sort(),
        ).toEqual(Object.keys(oracle.prototypeMembers ?? {}).sort());
        for (const name of Object.keys(oracle.prototypeMembers ?? {})) {
          const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
          expect(typeof descriptor?.get).toBe("function");
          expect(descriptor?.set).toBeUndefined();
        }
      });
    }
  }
});

describe("native platform absences", () => {
  test("Menu.sendActionToFirstResponder preserves its own static descriptor", () => {
    const descriptor = Object.getOwnPropertyDescriptor(
      electron.Menu,
      "sendActionToFirstResponder",
    );
    expect(descriptor).toEqual({
      value: IS_MACOS ? expect.any(Function) : undefined,
      writable: true,
      configurable: true,
      enumerable: false,
    });
    if (IS_MACOS) {
      expect(() => Reflect.construct(Object, [], descriptor!.value)).toThrow(
        TypeError,
      );
    }
  });

  test("members absent in upstream Electron have no own key and read as undefined", () => {
    const omitted: Record<string, Record<string, readonly string[]>> = {
      darwin: {
        clipboard: ["selection"],
        shell: ["writeShortcutLink", "readShortcutLink"],
        screen: [
          "screenToDipPoint",
          "dipToScreenPoint",
          "screenToDipRect",
          "dipToScreenRect",
        ],
      },
      linux: {
        shell: ["writeShortcutLink", "readShortcutLink"],
        screen: ["screenToDipRect", "dipToScreenRect"],
        nativeImage: ["createThumbnailFromPath"],
        nativeTheme: ["shouldDifferentiateWithoutColor"],
      },
      win32: {
        clipboard: ["selection"],
        nativeTheme: ["shouldDifferentiateWithoutColor"],
      },
    };
    const absent = omitted[process.platform];
    expect(absent).toBeDefined();
    for (const [bindingName, members] of Object.entries(absent ?? {})) {
      const binding = member(electron, bindingName) as object;
      for (const name of members) {
        expect(Object.prototype.hasOwnProperty.call(binding, name)).toBe(false);
        expect(() => Reflect.get(binding, name)).not.toThrow();
        expect(Reflect.get(binding, name)).toBeUndefined();
      }
    }
  });
});

describe("constructors", () => {
  test("new Menu() throws the typed refusal naming GH-556", () => {
    const caught = thrownBy(() => new electron.Menu());
    expectRefusal(caught, {
      kind: "constructor",
      member: "Menu",
      ticket: "GH-556",
    });
  });

  test("nonempty MIME-keyed ClipboardItem constructs; payload members still refuse naming GH-559", async () => {
    const item = new electron.ClipboardItem({
      "text/plain": "hello",
      "text/html": "<b>hello</b>",
    });
    expect(item).toBeInstanceOf(electron.ClipboardItem);
    expectRefusal(
      thrownBy(() => item.types),
      { kind: "property", member: "ClipboardItem.types", ticket: "GH-559" },
    );
    const result = item.getType("text/plain");
    expect(result).toBeInstanceOf(Promise);
    expectRefusal(await rejectionOf(result), {
      kind: "promise",
      member: "ClipboardItem.getType",
      ticket: "GH-559",
    });
  });

  test("ClipboardItem rejects missing, array, empty, inherited-only and symbol-only records", () => {
    const Loose = electron.ClipboardItem as unknown as new (
      ...args: unknown[]
    ) => unknown;
    const inherited = Object.create({ "text/plain": "inherited" });
    const symbolOnly = { [Symbol("text/plain")]: "x" };
    const nonenumerable = Object.defineProperty({}, "text/plain", {
      value: "x",
    });
    for (const invalid of [
      undefined,
      null,
      "text/plain",
      7,
      [],
      ["text/plain"],
      {},
      inherited,
      symbolOnly,
      nonenumerable,
    ]) {
      expect(() => new Loose(invalid)).toThrow(TypeError);
    }
    expect(() => new Loose()).toThrow(TypeError);
  });

  test("ClipboardItem snapshots enumerable payload getters once and propagates their errors", () => {
    const Loose = electron.ClipboardItem as unknown as new (
      ...args: unknown[]
    ) => unknown;
    let calls = 0;
    const good = Object.defineProperty({}, "text/plain", {
      enumerable: true,
      get() {
        calls += 1;
        return "hello";
      },
    });
    expect(new Loose(good)).toBeInstanceOf(electron.ClipboardItem);
    expect(calls).toBe(1);
    const sentinel = new Error("payload getter failed");
    const bad = Object.defineProperty({}, "text/plain", {
      enumerable: true,
      get() {
        throw sentinel;
      },
    });
    expect(() => new Loose(bad)).toThrow(sentinel);
  });
});

describe("UnsupportedMemberError classification", () => {
  test("UnsupportedMemberError rejects noncanonical issue IDs accepted by the broad template type", () => {
    const invalidTickets: readonly TrackingIssue[] = [
      "GH-0",
      "GH-5.2",
      "GH--1",
    ];
    for (const ticket of invalidTickets) {
      expect(
        () =>
          new electron.UnsupportedMemberError(
            "method",
            "shell.openExternal",
            ticket,
          ),
      ).toThrow(TypeError);
    }
    expect(
      isUnsupportedMemberError(
        new electron.UnsupportedMemberError(
          "property",
          "session.defaultSession",
          "GH-553",
        ),
      ),
    ).toBe(true);
  });

  test("isUnsupportedMemberError rejects missing or invalid refusal kinds", () => {
    const fields = {
      code: electron.UNSUPPORTED_MEMBER_CODE,
      member: "session.defaultSession",
      ticket: "GH-553",
    };

    expect(
      isUnsupportedMemberError(Object.assign(new Error("diagnostic"), fields)),
    ).toBe(false);
    expect(
      isUnsupportedMemberError(
        Object.assign(new Error("diagnostic"), fields, { kind: "invalid" }),
      ),
    ).toBe(false);
    expect(
      isUnsupportedMemberError(
        Object.assign(new Error("diagnostic"), fields, {
          kind: "property",
          member: 7,
        }),
      ),
    ).toBe(false);

    for (const kind of [
      "method",
      "promise",
      "property",
      "constructor",
    ] as const) {
      expect(
        isUnsupportedMemberError(
          Object.assign(new Error("diagnostic"), fields, { kind }),
        ),
      ).toBe(true);
    }
  });

  test("isUnsupportedMemberError requires a canonical GH issue ticket", () => {
    const fields = {
      code: electron.UNSUPPORTED_MEMBER_CODE,
      kind: "property",
      member: "session.defaultSession",
    };
    for (const ticket of [
      "not-an-issue",
      "GH-",
      "GH-0",
      "GH-01",
      "GH-5.2",
      "GH-553\n",
    ]) {
      expect(
        isUnsupportedMemberError(
          Object.assign(new Error("diagnostic"), fields, { ticket }),
        ),
      ).toBe(false);
    }
    for (const ticket of ["GH-1", "GH-553"]) {
      expect(
        isUnsupportedMemberError(
          Object.assign(new Error("diagnostic"), fields, { ticket }),
        ),
      ).toBe(true);
    }
  });

  test("isUnsupportedMemberError accepts only a KELD-COMPAT-013 refusal", () => {
    const refusal = thrownBy(() => electron.shell.beep());
    expect(isUnsupportedMemberError(refusal)).toBe(true);
    expect(
      isUnsupportedMemberError(new Error("KELD-COMPAT-013: not typed")),
    ).toBe(false);
    expect(
      isUnsupportedMemberError(
        Object.assign(new Error("other"), { code: "KELD-COMPAT-012" }),
      ),
    ).toBe(false);
    let kindReads = 0;
    const otherError = Object.assign(new Error("other"), {
      code: "KELD-COMPAT-012",
      member: "shell.beep",
      ticket: "GH-565",
    });
    Object.defineProperty(otherError, "kind", {
      get() {
        kindReads += 1;
        return "method";
      },
    });
    expect(isUnsupportedMemberError(otherError)).toBe(false);
    expect(kindReads).toBe(0);
    expect(isUnsupportedMemberError(undefined)).toBe(false);
    expect(electron.UNSUPPORTED_MEMBER_CODE).toBe("KELD-COMPAT-013");
  });
});
