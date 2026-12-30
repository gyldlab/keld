// Compiles the staged main process of one application (GH-1704 D-1, D-2).
//
// `keld build` runs this file with the pinned Bun, in the staged application root.
// The argument is one JSON request; standard output is one JSON answer:
//   {"compiled": true}                             the program is at `out`
//   {"compiled": false, "reasons": [text, ...]}    this application needs the ordinary main
// A defect of an input or of the compiler is neither: this process fails, and so does the build.
import { existsSync, readFileSync } from "node:fs";
import { createRequire, isBuiltin } from "node:module";
import { basename, dirname, join, relative, resolve } from "node:path";

const { entry, generated, preload, accepted, out } = JSON.parse(
  process.argv[2],
);
const root = process.cwd();
const TRANSPORT = "node_modules/@keld/kipc/transport.js";
const KELD_PACKAGES = ["electron", "@keld/api", "@keld/kipc"];
const ENTRY = "keld-compiled-entry.mjs";
const FACTS = "keld-compiled-facts.mjs";
const IDENTITY = "keld-compiled-identity.mjs";

const inRoot = (path) => relative(root, path);
const isKeldModule = (file) =>
  generated.includes(file) ||
  KELD_PACKAGES.some((name) => file.startsWith(`node_modules/${name}/`));
const isKeldImport = (specifier) =>
  KELD_PACKAGES.some(
    (name) => specifier === name || specifier.startsWith(`${name}/`),
  );

function fail(message) {
  console.error(message);
  process.exit(1);
}

const reasons = [];
const refuse = (file, why) => reasons.push(`${file}: ${why}`);

// A name that no program contains. It stands where an identity has no installed value.
const UNSUPPORTED = `__keld_${crypto.randomUUID().replaceAll("-", "")}`;
const MODULE_IDENTITY = Object.fromEntries(
  ["filename", "id", "path", "paths"].map((name) => [
    `module.${name}`,
    UNSUPPORTED,
  ]),
);
const identityKey = (file) => `m${Bun.hash(file).toString(36)}`;
const modules = [];

/** True when CommonJS code reads a path of its own `module` object. */
function readsModuleIdentity(code) {
  if (!/\bmodule\b/.test(code)) return false;
  try {
    // The parser replaces `module.id` only where `module` is no known name, as in
    // an ES module. This output is never compiled.
    return new Bun.Transpiler({ target: "bun", define: MODULE_IDENTITY })
      .transformSync(`${code}\nexport {};`)
      .includes(UNSUPPORTED);
  } catch {
    // CommonJS syntax that an ES module does not have, such as `return` outside a
    // function: nothing shows that the file is safe.
    return true;
  }
}

/** Bun's own parser puts the installed identity of `file` in the place of each name. */
function withInstalledIdentity(file, source, loader) {
  const identity = `globalThis.__keldCompiledModules.${identityKey(file)}`;
  const main = file === entry;
  const code = new Bun.Transpiler({
    loader,
    target: "bun",
    define: {
      "import.meta": UNSUPPORTED,
      "import.meta.main": String(main),
      "import.meta.url": `${identity}.url`,
      "import.meta.dir": `${identity}.dir`,
      "import.meta.dirname": `${identity}.dir`,
      "import.meta.path": `${identity}.path`,
      "import.meta.filename": `${identity}.path`,
      "import.meta.file": JSON.stringify(basename(file)),
      __dirname: `${identity}.dir`,
      __filename: `${identity}.path`,
      // The entry is an ES module, so Bun has no main CommonJS module.
      "require.main": "undefined",
      "require.resolve": UNSUPPORTED,
      "process.mainModule": UNSUPPORTED,
      // The compiler replaces these two with "production"; `Bun.env` stays a read.
      "process.env.NODE_ENV": "globalThis.Bun.env.NODE_ENV",
      "process.env.BUN_ENV": "globalThis.Bun.env.BUN_ENV",
    },
  }).transformSync(source);
  if (code.includes(UNSUPPORTED) || readsModuleIdentity(code))
    refuse(
      file,
      "uses a form of import.meta, module, process.mainModule or require.resolve that has no installed value in a compiled program",
    );
  // The compiler does not report a child that needs a script on disk. A false
  // match only selects the ordinary main.
  if (
    /["'`](?:node:)?(?:child_process|cluster|bun)["'`]|\bBun\.(?:spawn|spawnSync|\$)/.test(
      code,
    ) &&
    /\b(?:fork|execPath)\b/.test(code)
  )
    refuse(file, "may start a child process from this program");
  return code;
}

/** The file that the ordinary runtime loads for this import, or undefined. */
function resolveAsRuntime({ path, importer, kind }) {
  let found;
  try {
    found = kind.startsWith("require")
      ? createRequire(importer).resolve(path)
      : Bun.resolveSync(path, dirname(importer));
  } catch {
    // The compiler reports it, as a warning when the program can continue.
  }
  const from = inRoot(importer);
  if (
    (isKeldModule(from) || isKeldImport(path)) &&
    !(found && isKeldModule(inRoot(found)))
  )
    throw new Error(
      `the sealed Keld import "${path}" in ${from} resolves to ${found ?? "nothing"}, outside its sealed module`,
    );
  if (found && inRoot(found).startsWith(".."))
    refuse(from, `imports "${path}" from outside the application package`);
  return found;
}

const generatedSources = {
  [ENTRY]: `import "./${FACTS}";
import ${JSON.stringify(`./${preload}`)};
import "./${IDENTITY}";
import { bootHostSelectedEntry } from "./node_modules/@keld/api/app.js";
await bootHostSelectedEntry(async () => undefined);
await import(${JSON.stringify(`./${entry}`)});
`,
  // The launch-facts codec in the preload reads this constant and validates it.
  // An ordinary main gets the same constant from Bun's own --define.
  [FACTS]: `const name = "--define=__KELD_HOST_LAUNCH_FACTS__:";
const found = process.argv.filter((argument) => argument.startsWith(name));
let value = null;
try {
  if (found.length === 1) value = JSON.parse(found[0].slice(name.length));
} catch {}
Object.defineProperty(globalThis, "__KELD_HOST_LAUNCH_FACTS__", { value });
`,
};
const identitySource = () => `import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { hostLaunchFacts } from "./${TRANSPORT}";
const modules = {};
for (const [key, file] of ${JSON.stringify(modules.sort().map((file) => [identityKey(file), file]))}) {
  const path = join(hostLaunchFacts.root, file);
  modules[key] = Object.freeze({ path, dir: dirname(path), url: pathToFileURL(path).href });
}
Object.defineProperty(globalThis, "__keldCompiledModules", { value: Object.freeze(modules) });
const main = join(hostLaunchFacts.root, ${JSON.stringify(entry)});
process.argv.splice(0, process.argv.length, process.execPath, main);
Bun.main = main;
`;
for (const file of [ENTRY, FACTS, IDENTITY])
  if (existsSync(file))
    throw new Error(
      `the application file ${file} has a name that Keld needs; rename it`,
    );

const plugin = {
  name: "keld-compiled-main",
  setup(build) {
    build.onResolve({ filter: /.*/ }, (request) => {
      if (request.kind.startsWith("entry") || isBuiltin(request.path)) return;
      if (request.importer === join(root, ENTRY))
        return { path: join(root, request.path) };
      const path = resolveAsRuntime(request);
      return path && { path };
    });
    build.onLoad({ filter: /.*/ }, async ({ path, loader, defer }) => {
      const file = inRoot(path);
      if (file === IDENTITY) {
        // Every other module is loaded now, so the list is complete.
        await defer();
        if (reasons.length > 0) throw new Error("not eligible");
        return { contents: identitySource(), loader: "js" };
      }
      if (file in generatedSources)
        return { contents: generatedSources[file], loader: "js" };
      if (isKeldModule(file)) return;
      if (["js", "jsx", "ts"].includes(loader)) {
        modules.push(file);
        const source = readFileSync(path, "utf8");
        return {
          contents: withInstalledIdentity(file, source, loader),
          loader: "js",
        };
      }
      if (!["json", "jsonc", "json5", "toml", "yaml", "text"].includes(loader))
        refuse(
          file,
          `is loaded as "${loader}", which a compiled main cannot contain`,
        );
    });
  },
};

const built = await Bun.build({
  // The transport keeps its own name, bytes and entry point (D-2).
  entrypoints: [join(root, ENTRY), join(root, TRANSPORT)],
  files: Object.fromEntries(
    [ENTRY, FACTS, IDENTITY].map((file) => [join(root, file), ""]),
  ),
  root,
  target: "bun",
  throw: false,
  metafile: true,
  // Nothing outside the staged application selects a file or an option.
  tsconfig: "/dev/null",
  env: "disable",
  // `bun run` ignores "sideEffects": false, so every import must stay.
  ignoreDCEAnnotations: true,
  define: {
    "process.env.KELD_NATIVE_WINDOW_FACADE": '"1"',
    __KELD_RUNTIME_PROCESS_FACTS__: "true",
  },
  plugins: [plugin],
  compile: {
    aot: true,
    outfile: out,
    autoloadDotenv: false,
    autoloadBunfig: false,
    autoloadTsconfig: false,
    autoloadPackageJson: false,
  },
});

/** The installed package that `file` belongs to. */
function packageOf(file) {
  for (let folder = dirname(file); ; folder = dirname(folder)) {
    const manifest = join(root, folder, "package.json");
    if (existsSync(manifest)) {
      const { name, version } = JSON.parse(readFileSync(manifest, "utf8"));
      if (name && version) return { name, version };
    }
    if (folder === ".") return {};
  }
}

const used = [];
if (reasons.length === 0) {
  const errors = built.logs.filter(({ level }) => level === "error");
  if (!built.success || errors.length > 0)
    fail(
      errors
        .map(({ message, position }) =>
          position?.file ? `${inRoot(position.file)}: ${message}` : message,
        )
        .join("\n") || "the compiler failed without a message",
    );
  const format = Object.entries(built.metafile.inputs).find(
    ([path]) => inRoot(resolve(root, path)) === entry,
  )?.[1].format;
  if (format !== "esm") refuse(entry, "the entry is a CommonJS module");
  for (const { message, position } of built.logs) {
    const file = position?.file ? inRoot(position.file) : "(no file)";
    if (isKeldModule(file)) continue;
    const code = /^(TS\d+): /.exec(message)?.[1];
    const { name, version } = packageOf(file);
    const match = accepted.find(
      (warning) =>
        warning.code === code &&
        warning.package === name &&
        warning.version === version,
    );
    if (match) used.push(match);
    else refuse(file, `${message} [package ${name}@${version}]`);
  }
  const unused = accepted.filter((warning) => !used.includes(warning));
  if (unused.length > 0)
    fail(
      `no compiler warning matches the accepted ${unused.map((warning) => `"${warning.code} ${warning.package}@${warning.version}"`).join(", ")}; correct or remove it in keld.build.ts`,
    );
}
console.log(
  JSON.stringify(
    reasons.length > 0
      ? { compiled: false, reasons: [...new Set(reasons)].sort() }
      : { compiled: true },
  ),
);
