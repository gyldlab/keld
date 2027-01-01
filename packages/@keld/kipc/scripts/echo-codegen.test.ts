import { describe, expect, test } from "bun:test";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, relative, resolve } from "node:path";

import {
  assertEchoArtifactFresh,
  assertFsArtifactFresh,
  renderAuthBinding,
  renderEchoDeclarations,
  renderFsBinding,
  renderLifecycleUnitEvents,
  renderRuntimeProcessBinding,
} from "./echo-codegen.ts";
import {
  decodeFsResponse,
  encodeFsRequest,
  type FsRequest,
} from "../../api/src/fs.generated.ts";
import { MAX_FRAME_LEN } from "../src/transport.ts";
import { pathToFileURL } from "node:url";

// KEL-177: CLI computation/formatting contracts belong beside the generator's
// existing semantic cases. Revisit this module's size when those owners split.
const generationOutputs = [
  "crates/keld-cli/templates/hello/src/echo.generated.ts",
  "packages/@keld/api/src/echo.generated.ts",
  "packages/@keld/api/src/fs.generated.ts",
  "packages/@keld/api/src/auth.generated.ts",
  "packages/@keld/kipc/src/transport.ts",
  "packages/@keld/api/src/dialog.generated.ts",
  "packages/@keld/kipc/src/compat-control.generated.ts",
  "packages/@keld/api/src/window-codec.ts",
  "packages/@keld/api/src/types/wire.ts",
  "packages/@keld/api/src/menu.generated.ts",
  "packages/@keld/kipc/src/runtime-process.generated.ts",
];

function withGeneratorCheckout(
  run: (root: string) => void,
  inheritedEnvironment: NodeJS.ProcessEnv = process.env,
): void {
  const parent = mkdtempSync(resolve(tmpdir(), "keld-generation-contract-"));
  const root = resolve(parent, "fixture");
  const initializeRepository = (cwd: string) => {
    // Match the CLI fixture policy: caller Git/config/template controls do not
    // belong to either disposable repository, including case-insensitive Windows keys.
    const env = { ...inheritedEnvironment };
    for (const key of Object.keys(env)) {
      const upper = key.toUpperCase();
      if (
        upper.startsWith("GIT_") ||
        ["HOME", "USERPROFILE", "XDG_CONFIG_HOME"].includes(upper)
      )
        delete env[key];
    }
    const home = resolve(parent, "git-home");
    mkdirSync(home, { recursive: true });
    env.HOME = home;
    env.USERPROFILE = home;
    env.XDG_CONFIG_HOME = home;
    env.GIT_CONFIG_NOSYSTEM = "1";
    for (const args of [
      ["init", "--quiet", "--template="],
      ["config", "--local", "maintenance.auto", "false"],
    ]) {
      const result = Bun.spawnSync(["git", ...args], { cwd, env });
      expect(result.exitCode, result.stderr.toString()).toBe(0);
    }
  };
  try {
    mkdirSync(root);
    // Reproduce managed scratch: the enclosing repository ignores this checkout.
    // Its own Git root must keep native formatting from returning ignored input unchanged.
    initializeRepository(parent);
    writeFileSync(resolve(parent, ".gitignore"), "fixture/\n");
    initializeRepository(root);
    for (const path of [
      ...generationOutputs,
      "packages/@keld/kipc/scripts/echo-codegen.ts",
      "packages/@keld/kipc/src/launch-facts.ts",
      "packages/@keld/kipc/scripts/menu-codegen.ts",
      "crates/keld-native/src/menu.rs",
      "crates/keld-ipc/src/echo.rs",
      "crates/keld-ipc/src/lifecycle.rs",
      "crates/keld-ipc/src/channel_table.rs",
      "crates/keld-ipc/src/compat_control.rs",
      "crates/keld-ipc/src/window.rs",
      "crates/keld-native/src/fs.rs",
      "crates/keld-native/src/auth/mod.rs",
      "crates/keld-native/src/dialog.rs",
    ]) {
      mkdirSync(dirname(resolve(root, path)), { recursive: true });
      cpSync(
        resolve(import.meta.dir, "../../../..", path),
        resolve(root, path),
      );
    }
    writeFileSync(resolve(root, "bunfig.toml"), "[fmt]\nignorePatterns = []\n");
    run(root);
  } finally {
    rmSync(parent, { recursive: true, force: true });
  }
}

test("generator checkout preserves caller Git configuration and excludes templates", () => {
  const caller = mkdtempSync(resolve(tmpdir(), "keld-generator-caller-"));
  try {
    const template = resolve(caller, "template");
    mkdirSync(template);
    writeFileSync(resolve(template, "caller-template-marker"), "caller-owned");
    const config = "[init]\n\ttemplateDir = " + JSON.stringify(template) + "\n";
    const sentinel = resolve(caller, "caller.config");
    const homeConfig = resolve(caller, ".gitconfig");
    const xdgConfig = resolve(caller, "git/config");
    mkdirSync(dirname(xdgConfig));
    for (const path of [sentinel, homeConfig, xdgConfig])
      writeFileSync(path, config);
    // A real external Git directory catches inherited location controls that
    // would redirect `git init` or `git config --local` outside the checkout.
    const externalGitDir = resolve(caller, "external.git");
    withGeneratorCheckout((root) => {
      cpSync(resolve(root, ".git"), externalGitDir, { recursive: true });
    });
    const externalGitFiles = [
      resolve(externalGitDir, "config"),
      resolve(externalGitDir, "HEAD"),
    ];
    const externalGitBefore = externalGitFiles.map((path) =>
      readFileSync(path),
    );
    const externalIndex = resolve(caller, "external.index");
    // Separate cases prove environment template redirection and HOME/XDG lookup
    // cannot populate either .git directory or modify the caller's own Git files.
    for (const templateControl of [false, true]) {
      for (const redirectGitDir of [false, true]) {
        const env = {
          ...process.env,
          HOME: caller,
          USERPROFILE: caller,
          XDG_CONFIG_HOME: caller,
          GIT_CONFIG: sentinel,
          ...(templateControl ? { GIT_TEMPLATE_DIR: template } : {}),
          ...(redirectGitDir
            ? {
                GIT_DIR: externalGitDir,
                GIT_COMMON_DIR: externalGitDir,
                GIT_WORK_TREE: caller,
                GIT_INDEX_FILE: externalIndex,
              }
            : {}),
        };
        withGeneratorCheckout((root) => {
          for (const repository of [dirname(root), root]) {
            expect(existsSync(resolve(repository, ".git/HEAD"))).toBe(true);
            expect(
              existsSync(resolve(repository, ".git/caller-template-marker")),
            ).toBe(false);
            expect(
              readFileSync(resolve(repository, ".git/config"), "utf8"),
            ).toContain("auto = false");
          }
        }, env);
        for (const path of [sentinel, homeConfig, xdgConfig])
          expect(readFileSync(path, "utf8"), path).toBe(config);
        externalGitFiles.forEach((path, index) =>
          expect(readFileSync(path), path).toEqual(externalGitBefore[index]),
        );
        expect(existsSync(externalIndex)).toBe(false);
      }
    }
  } finally {
    rmSync(caller, { recursive: true, force: true });
  }
});

function runGenerator(root: string, command: "generate" | "check") {
  return Bun.spawnSync(
    [
      process.execPath,
      resolve(root, "packages/@keld/kipc/scripts/echo-codegen.ts"),
      command,
    ],
    { cwd: root },
  );
}

test("late transport computation failure leaves every destination unchanged", () => {
  withGeneratorCheckout((root) => {
    const echo = resolve(root, "crates/keld-ipc/src/echo.rs");
    writeFileSync(
      echo,
      readFileSync(echo, "utf8").replaceAll(
        "pub count: u32,",
        "pub attempts: u32,",
      ),
    );
    const transport = resolve(root, generationOutputs[4]);
    writeFileSync(
      transport,
      readFileSync(transport, "utf8").replace(
        "// @generated-end channel-table",
        "// missing-end channel-table",
      ),
    );
    const before = generationOutputs.map((path) =>
      readFileSync(resolve(root, path)),
    );
    const result = runGenerator(root, "generate");
    expect(result.exitCode).not.toBe(0);
    expect(result.stderr.toString()).toContain(
      "exactly one channel-table region",
    );
    expect(result.stderr.toString()).not.toContain("ENOENT");
    generationOutputs.forEach((path, index) => {
      expect(readFileSync(resolve(root, path)), path).toEqual(before[index]);
    });
  });
});

test("generation preserves valid unformatted manual transport bytes", () => {
  withGeneratorCheckout((root) => {
    const path = resolve(root, generationOutputs[4]);
    const manual = "\nexport const manualFormattingControl={answer:42};\n";
    writeFileSync(path, readFileSync(path, "utf8") + manual);
    const result = runGenerator(root, "generate");
    expect(result.stderr.toString()).toBe("");
    expect(result.exitCode).toBe(0);
    expect(readFileSync(path, "utf8").endsWith(manual)).toBe(true);
    expect(runGenerator(root, "check").exitCode).toBe(0);
  });
});

test("generation and freshness honor real destination-specific Bun overrides", () => {
  withGeneratorCheckout((root) => {
    writeFileSync(
      resolve(root, "bunfig.toml"),
      `[fmt]
ignorePatterns = []
[[fmt.overrides]]
files = ["packages/@keld/api/src/*.generated.ts", "packages/@keld/kipc/src/transport.ts"]
options = { semi = false, printWidth = 120 }
`,
    );
    const result = runGenerator(root, "generate");
    expect(result.stderr.toString()).toBe("");
    expect(result.exitCode).toBe(0);
    expect(readFileSync(resolve(root, generationOutputs[0]), "utf8")).toContain(
      "message: string;",
    );
    expect(readFileSync(resolve(root, generationOutputs[1]), "utf8")).toContain(
      "message: string\n",
    );
    for (const path of generationOutputs.slice(0, 4)) {
      const check = Bun.spawnSync(
        [
          process.execPath,
          "fmt",
          "--no-script",
          "--no-config",
          "--no-editorconfig",
          "--ignore-path=.gitignore",
          "--check",
          path,
        ],
        { cwd: root },
      );
      expect(
        check.exitCode,
        check.stderr.toString() + check.stdout.toString(),
      ).toBe(0);
    }
    expect(readFileSync(resolve(root, generationOutputs[4]), "utf8")).toContain(
      "export const HANDSHAKE_CHANNEL = 0\n",
    );
    expect(runGenerator(root, "check").exitCode).toBe(0);
    const before = generationOutputs.map((path) =>
      readFileSync(resolve(root, path)),
    );
    expect(runGenerator(root, "generate").exitCode).toBe(0);
    generationOutputs.forEach((path, index) =>
      expect(readFileSync(resolve(root, path))).toEqual(before[index]),
    );
  });
});

const repositoryRoot = resolve(import.meta.dir, "../../../..");
const echoSource = readFileSync(
  resolve(repositoryRoot, "crates/keld-ipc/src/echo.rs"),
  "utf8",
);
const generatedPath = resolve(
  repositoryRoot,
  "crates/keld-cli/templates/hello/src/echo.generated.ts",
);
const apiGeneratedPath = resolve(
  repositoryRoot,
  "packages/@keld/api/src/echo.generated.ts",
);
const adapterPath = resolve(
  repositoryRoot,
  "crates/keld-cli/templates/hello/src/kipc.ts",
);
const bodyPath = resolve(
  repositoryRoot,
  "crates/keld-cli/templates/hello/src/main-body.ts",
);
const transportPath = resolve(
  repositoryRoot,
  "packages/@keld/kipc/src/transport.ts",
);
const packageRoot = resolve(import.meta.dir, "..");

const expectedCurrentDeclarations = `// @generated by packages/@keld/kipc/scripts/echo-codegen.ts.
// Source: crates/keld-ipc/src/echo.rs. Do not edit by hand.

export interface EchoRequest {
  message: string;
  /** Rust u32 domain: integer in 0..=4_294_967_295; runtime bounds stay in the postcard codec. */
  count: number;
}

export interface EchoResponse {
  message: string;
  /** Rust u32 domain: integer in 0..=4_294_967_295; runtime bounds stay in the postcard codec. */
  count: number;
}
`;

function withTemporaryComposition(run: (directory: string) => void): void {
  const directory = mkdtempSync(resolve(tmpdir(), "keld-echo-codegen-"));
  try {
    writeFileSync(
      resolve(directory, "main.ts"),
      `${readFileSync(adapterPath, "utf8")}\n${readFileSync(bodyPath, "utf8")}`,
    );
    writeFileSync(
      resolve(directory, "kipc-transport.ts"),
      readFileSync(transportPath),
    );
    run(directory);
  } finally {
    rmSync(directory, { force: true, recursive: true });
  }
}

function typecheckComposition(
  directory: string,
): ReturnType<typeof Bun.spawnSync> {
  const typeRoots = resolve(packageRoot, "node_modules/@types").replaceAll(
    "\\",
    "/",
  );
  writeFileSync(
    resolve(directory, "tsconfig.json"),
    JSON.stringify({
      compilerOptions: {
        allowImportingTsExtensions: true,
        isolatedModules: true,
        lib: ["ES2024"],
        module: "Preserve",
        moduleDetection: "force",
        moduleResolution: "Bundler",
        noEmit: true,
        strict: true,
        target: "ES2024",
        typeRoots: [typeRoots],
        types: ["bun"],
      },
      include: ["*.ts"],
    }),
  );
  return Bun.spawnSync(
    [
      process.execPath,
      "run",
      "tsc",
      "--project",
      resolve(directory, "tsconfig.json"),
    ],
    { cwd: packageRoot, env: process.env },
  );
}

interface TypeScriptSource {
  path: string;
  source: string;
}

function productionTypeScriptSources(root: string): TypeScriptSource[] {
  const sources: TypeScriptSource[] = [];
  const visit = (directory: string): void => {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      if (entry.name === "node_modules") continue;
      const path = resolve(directory, entry.name);
      if (entry.isDirectory()) {
        visit(path);
      } else if (
        entry.isFile() &&
        entry.name.endsWith(".ts") &&
        !entry.name.endsWith(".test.ts") &&
        path !== generatedPath &&
        path !== apiGeneratedPath
      ) {
        sources.push({
          path: relative(repositoryRoot, path),
          source: readFileSync(path, "utf8"),
        });
      }
    }
  };
  visit(root);
  return sources;
}

function assertNoHandWrittenEchoPayload(
  sources: readonly TypeScriptSource[],
): void {
  for (const candidate of sources) {
    expect(candidate.source, candidate.path).not.toMatch(
      /\b(?:export\s+)?(?:interface|type)\s+Echo(?:Request|Response)\b/,
    );
  }
}

describe("echo declaration generator", () => {
  test("renders current Rust-owned declarations deterministically", () => {
    const first = renderEchoDeclarations(echoSource);
    const second = renderEchoDeclarations(echoSource);
    expect(first).toBe(second);
    expect(first).toBe(expectedCurrentDeclarations);
  });

  test("supported Rust field changes deterministically change the output", () => {
    const renamed = echoSource.replaceAll(
      "pub count: u32,",
      "pub attempts: u32,",
    );
    const added = echoSource.replace(
      "pub message: String,\n    /// Repeat count metadata",
      "pub message: String,\n    pub label: String,\n    /// Repeat count metadata",
    );
    const typeChanged = echoSource.replaceAll(
      "pub count: u32,",
      "pub count: String,",
    );

    expect(renderEchoDeclarations(renamed)).toContain("attempts: number;");
    expect(renderEchoDeclarations(renamed)).not.toContain("count: number;");
    expect(renderEchoDeclarations(added)).toContain("label: string;");
    expect(renderEchoDeclarations(typeChanged)).toContain("count: string;");
    expect(renderEchoDeclarations(typeChanged)).not.toContain(
      "Rust u32 domain",
    );
    expect(renderEchoDeclarations(renamed)).not.toBe(
      expectedCurrentDeclarations,
    );
    expect(renderEchoDeclarations(added)).not.toBe(expectedCurrentDeclarations);
    expect(renderEchoDeclarations(typeChanged)).not.toBe(
      expectedCurrentDeclarations,
    );
  });

  test("committed bytes are fresh and stale or hand-edited bytes fail", () => {
    const committed = readFileSync(generatedPath);
    const apiCommitted = readFileSync(apiGeneratedPath);
    expect(() => assertEchoArtifactFresh(echoSource, committed)).not.toThrow();
    expect(() =>
      assertEchoArtifactFresh(echoSource, apiCommitted, apiGeneratedPath),
    ).not.toThrow();
    expect(apiCommitted).toEqual(committed);
    expect(() =>
      assertEchoArtifactFresh(
        echoSource,
        Buffer.concat([committed, Buffer.from("// edit\n")]),
      ),
    ).toThrow("stale");
    const renamed = echoSource.replaceAll(
      "pub count: u32,",
      "pub attempts: u32,",
    );
    expect(() => assertEchoArtifactFresh(renamed, committed)).toThrow("stale");
  });

  test("admits rustfmt field docs but rejects unsupported or lossy shapes", () => {
    expect(() => renderEchoDeclarations(echoSource)).not.toThrow();

    const unsupported = [
      [
        "unsupported type",
        echoSource.replace("pub count: u32,", "pub count: u64,"),
      ],
      [
        "field attribute",
        echoSource.replace(
          "    pub count: u32,",
          "    #[serde(default)]\n    pub count: u32,",
        ),
      ],
      ["private field", echoSource.replace("pub count: u32,", "count: u32,")],
      [
        "malformed field",
        echoSource.replace("pub count: u32,", "pub count: u32"),
      ],
      [
        "tuple struct",
        echoSource.replace(
          "pub struct EchoRequest {\n    /// Message to echo back.\n    pub message: String,\n    /// Repeat count metadata (demonstrates structured fields).\n    pub count: u32,\n}",
          "pub struct EchoRequest(pub String, pub u32);",
        ),
      ],
      [
        "generic struct",
        echoSource.replace(
          "pub struct EchoRequest {",
          "pub struct EchoRequest<T> {",
        ),
      ],
      [
        "arbitrary body line",
        echoSource.replace(
          "    pub count: u32,",
          "    const BAD: u32 = 1;\n    pub count: u32,",
        ),
      ],
    ] as const;

    for (const [label, source] of unsupported) {
      expect(() => renderEchoDeclarations(source), label).toThrow(
        /echo codegen:/,
      );
    }
  });

  test("requires exactly one named request and response struct", () => {
    expect(() =>
      renderEchoDeclarations(
        echoSource.replace("EchoRequest", "MissingRequest"),
      ),
    ).toThrow("EchoRequest");
    expect(() =>
      renderEchoDeclarations(`${echoSource}\n${echoSource}`),
    ).toThrow("duplicate");
  });

  test("generated declarations are the sole payload owner and stay type-only", () => {
    const generated = readFileSync(generatedPath, "utf8");
    const apiGenerated = readFileSync(apiGeneratedPath, "utf8");
    const adapter = readFileSync(adapterPath, "utf8");

    const assertOwnership = (candidate: string): void => {
      expect(candidate).toContain(
        'import type { EchoRequest, EchoResponse } from "./echo.generated.ts";',
      );
      expect(candidate).toContain(
        'export type { EchoRequest, EchoResponse } from "./echo.generated.ts";',
      );
      expect(candidate).not.toMatch(
        /(?:interface|type)\s+Echo(?:Request|Response)\b/,
      );
      expect(candidate).toContain(
        "async echo(request: EchoRequest): Promise<EchoResponse>",
      );
    };

    assertOwnership(adapter);
    expect(generated.match(/export interface EchoRequest\b/g)).toHaveLength(1);
    expect(generated.match(/export interface EchoResponse\b/g)).toHaveLength(1);
    expect(apiGenerated).toBe(generated);
    expect(generated).not.toContain("EchoClient");
    expect(generated).not.toMatch(/^export (?:const|class|function)\b/m);

    const productionSources = [
      ...productionTypeScriptSources(resolve(repositoryRoot, "crates")),
      ...productionTypeScriptSources(resolve(repositoryRoot, "packages")),
    ];
    assertNoHandWrittenEchoPayload(productionSources);

    const localDeclaration = `${adapter}\ninterface EchoRequest { message: string; count: number }\n`;
    expect(() => assertOwnership(localDeclaration)).toThrow();
    const transportDeclaration = productionSources.map((candidate) =>
      candidate.path.replaceAll("\\", "/") ===
      "packages/@keld/kipc/src/transport.ts"
        ? {
            ...candidate,
            source: `${candidate.source}\nexport interface EchoRequest { message: string; count: number }\n`,
          }
        : candidate,
    );
    expect(() =>
      assertNoHandWrittenEchoPayload(transportDeclaration),
    ).toThrow();
  });

  test("exact shipping composition typechecks and a generated rename exposes stale production use", () => {
    withTemporaryComposition((directory) => {
      writeFileSync(
        resolve(directory, "echo.generated.ts"),
        renderEchoDeclarations(echoSource),
      );
      const baseline = typecheckComposition(directory);
      expect(new TextDecoder().decode(baseline.stderr)).toBe("");
      expect(baseline.exitCode).toBe(0);

      const renamed = echoSource.replaceAll(
        "pub count: u32,",
        "pub attempts: u32,",
      );
      writeFileSync(
        resolve(directory, "echo.generated.ts"),
        renderEchoDeclarations(renamed),
      );
      const drift = typecheckComposition(directory);
      const diagnostic =
        new TextDecoder().decode(drift.stdout) +
        new TextDecoder().decode(drift.stderr);
      expect(drift.exitCode).not.toBe(0);
      expect(diagnostic).toContain("count");
      expect(diagnostic).toContain("EchoRequest");
    });
  });

  test("type-only generated file stays out of runtime staging and a value edge fails resolution", () => {
    withTemporaryComposition((directory) => {
      const environment = { ...process.env };
      delete environment.KELD_APP_LINK;
      const baseline = Bun.spawnSync(
        [process.execPath, "run", resolve(directory, "main.ts")],
        {
          cwd: directory,
          env: environment,
        },
      );
      const baselineOutput =
        new TextDecoder().decode(baseline.stdout) +
        new TextDecoder().decode(baseline.stderr);
      expect(baseline.exitCode).toBe(1);
      expect(baselineOutput).toContain("KELD-CLI-010");
      expect(baselineOutput).not.toContain("echo.generated.ts");

      const mainPath = resolve(directory, "main.ts");
      const valueUse = readFileSync(mainPath, "utf8").replace(
        'import type { EchoRequest, EchoResponse } from "./echo.generated.ts";',
        'import { EchoRequest, type EchoResponse } from "./echo.generated.ts";\nvoid EchoRequest;',
      );
      writeFileSync(mainPath, valueUse);
      const mutation = Bun.spawnSync([process.execPath, "run", mainPath], {
        cwd: directory,
        env: environment,
      });
      const mutationOutput =
        new TextDecoder().decode(mutation.stdout) +
        new TextDecoder().decode(mutation.stderr);
      expect(mutation.exitCode).not.toBe(0);
      expect(mutationOutput).toContain("echo.generated.ts");
      expect(mutationOutput).not.toContain("KELD-CLI-010");
    });
  });
});

const fsSource = readFileSync(
  resolve(repositoryRoot, "crates/keld-native/src/fs.rs"),
  "utf8",
);
const fsGeneratedPath = resolve(
  repositoryRoot,
  "packages/@keld/api/src/fs.generated.ts",
);
interface FsFixtureVector {
  name: string;
  direction: "request" | "response";
  variant: "Read" | "Write";
  path: string;
  content: Uint8Array;
  wire: Uint8Array;
}

const fsVectors = readFileSync(
  resolve(
    repositoryRoot,
    "crates/keld-native/tests/fixtures/fs-payload-v0.tsv",
  ),
  "utf8",
)
  .split("\n")
  .filter((line) => line.length !== 0 && !line.startsWith("#"))
  .map((line): FsFixtureVector => {
    const fields = line.split("\t");
    if (fields.length !== 6) throw new Error(`invalid FS fixture row: ${line}`);
    const [name, direction, variant, path, content, wire] = fields;
    if (direction !== "request" && direction !== "response")
      throw new Error(`invalid FS fixture direction: ${direction}`);
    if (variant !== "Read" && variant !== "Write")
      throw new Error(`invalid FS fixture variant: ${variant}`);
    const fromHex = (value: string): Uint8Array =>
      value === "-"
        ? new Uint8Array()
        : new Uint8Array(Buffer.from(value, "hex"));
    return {
      name,
      direction,
      variant,
      path,
      content: fromHex(content),
      wire: fromHex(wire),
    };
  });

async function withFsBinding(
  source: string,
  run: (binding: typeof import("../../api/src/fs.generated.ts")) => void,
): Promise<void> {
  const directory = mkdtempSync(resolve(tmpdir(), "keld-fs-codegen-"));
  try {
    const path = resolve(directory, "fs.generated.ts");
    writeFileSync(
      path,
      renderFsBinding(source).replace(
        'from "@keld/kipc"',
        `from "${pathToFileURL(transportPath).href}"`,
      ),
    );
    const binding = (await import(
      pathToFileURL(path).href
    )) as typeof import("../../api/src/fs.generated.ts");
    run(binding);
  } finally {
    rmSync(directory, { force: true, recursive: true });
  }
}

function semanticRequest(vector: (typeof fsVectors)[number]): FsRequest {
  if (vector.variant === "Read") return { variant: "Read", path: vector.path };
  if (vector.variant === "Write")
    return { variant: "Write", path: vector.path, bytes: vector.content };
  throw new Error(`unknown request vector ${vector.name}`);
}

describe("bounded native filesystem binding", () => {
  test("Rust enums own deterministic checked-in binding and stale bytes fail", () => {
    const artifact = readFileSync(fsGeneratedPath);
    expect(renderFsBinding(fsSource)).toBe(renderFsBinding(fsSource));
    expect(() => assertFsArtifactFresh(fsSource, artifact)).not.toThrow();
    expect(() =>
      assertFsArtifactFresh(
        fsSource,
        Buffer.concat([artifact, Buffer.from("// edit\n")]),
      ),
    ).toThrow("stale");
    const changed = fsSource.replace(
      "pub enum FsRequest {",
      "pub enum MissingFsRequest {",
    );
    expect(() => assertFsArtifactFresh(changed, artifact)).toThrow("FsRequest");
    const reordered = fsSource.replace(
      "        path: String,\n        /// Bounded content bytes.\n        bytes: Vec<u8>,",
      "        bytes: Vec<u8>,\n        path: String,",
    );
    expect(() => assertFsArtifactFresh(reordered, artifact)).toThrow("stale");
  });

  test("admitted grammar rejects serde, discriminants, tuple/private/generic and unknown shapes", () => {
    const mutations = [
      fsSource.replace("pub enum FsRequest {", "enum FsRequest {"),
      fsSource.replace("pub enum FsRequest {", "pub(crate) enum FsRequest {"),
      fsSource.replace("pub enum FsRequest {", "pub enum FsRequest<T> {"),
      fsSource.replace(
        "pub enum FsRequest {",
        '#[serde(tag = "kind")]\npub enum FsRequest {',
      ),
      fsSource.replace(
        "pub enum FsRequest {",
        '#[serde(\n    tag = "kind"\n)]\npub enum FsRequest {',
      ),
      fsSource.replace(
        "pub enum FsRequest {",
        "#[cfg(unix)]\npub enum FsRequest {",
      ),
      fsSource.replace(
        "pub enum FsRequest {",
        "#[repr(u8)]\npub enum FsRequest {",
      ),
      fsSource.replace(
        "    Write,",
        '    #[serde(rename = "write")]\n    Write,',
      ),
      fsSource.replace("    Write,", "    Write = 3,"),
      fsSource.replace("    Write,", "    Write(String),"),
      fsSource.replace("        bytes: Vec<u8>,", "        bytes: Vec<u16>,"),
      fsSource.replace(
        "        bytes: Vec<u8>,",
        "        pub bytes: Vec<u8>,",
      ),
      fsSource.replace(
        "        bytes: Vec<u8>,",
        "        #[serde(skip)]\n        bytes: Vec<u8>,",
      ),
      fsSource.replace("        path: String,", "        other: String,"),
      fsSource.replace(
        "        path: String,",
        "        path: String,\n        path: String,",
      ),
      fsSource.replace("    Write,", "    Other,"),
      `${fsSource}\n${fsSource}`,
      `#![cfg(unix)]\n${fsSource}`,
    ];
    for (const source of mutations)
      expect(() => renderFsBinding(source)).toThrow(/echo codegen:/);
  });

  test("shared Rust semantic fixtures pin both requests and responses, including Unicode and multibyte lengths", () => {
    expect(fsVectors.map((vector) => vector.name)).toEqual([
      "read-path",
      "read-unicode",
      "write-empty",
      "write-binary",
      "write-unicode",
      "write-long",
      "read-empty-result",
      "read-binary-result",
      "read-unicode-result",
      "read-long-result",
      "write-result",
    ]);
    for (const vector of fsVectors) {
      if (vector.direction === "request") {
        expect(encodeFsRequest(semanticRequest(vector)), vector.name).toEqual(
          vector.wire,
        );
      } else {
        const result = decodeFsResponse(vector.wire);
        expect(result.variant, vector.name).toBe(vector.variant);
        if (result.variant === "Read")
          expect(result.bytes, vector.name).toEqual(vector.content);
        for (let end = 0; end < vector.wire.byteLength; end += 1) {
          expect(
            () => decodeFsResponse(vector.wire.subarray(0, end)),
            `${vector.name} prefix ${end}`,
          ).toThrow("KELD-IPC-003");
        }
        expect(
          () => decodeFsResponse(new Uint8Array([...vector.wire, 0])),
          vector.name,
        ).toThrow("KELD-IPC-003");
      }
    }
  });

  test("invalid inputs, unknown variants, malformed lengths and trailing bytes use the local codec failure", () => {
    for (const payload of [
      [],
      [2],
      [0x80],
      [0xff, 0xff, 0xff, 0xff, 0x10],
      [0, 5, 0],
      [1, 0],
    ]) {
      expect(() => decodeFsResponse(new Uint8Array(payload))).toThrow(
        "KELD-IPC-003",
      );
    }
    expect(() => decodeFsResponse(null as unknown as Uint8Array)).toThrow(
      "KELD-IPC-003",
    );
    for (const request of [
      null,
      { variant: "Other", path: "/p" },
      { variant: "Read", path: 42 },
      { variant: "Read", path: "\ud800" },
      { variant: "Read", path: "\udc00" },
      { variant: "Write", path: "/p", bytes: [1, 2] },
    ])
      expect(() => encodeFsRequest(request as unknown as FsRequest)).toThrow(
        "KELD-IPC-003",
      );
  });

  test("request bytes are snapshotted and response bytes never alias transport payload", () => {
    const backing = new Uint8Array([9, 0, 0xff, 0x41, 8]);
    const payload = encodeFsRequest({
      variant: "Write",
      path: "/p",
      bytes: backing.subarray(1, 4),
    });
    backing.fill(7);
    expect(payload).toEqual(
      new Uint8Array([1, 2, 0x2f, 0x70, 3, 0, 0xff, 0x41]),
    );
    for (const wire of [
      new Uint8Array([0, 3, 0, 0xff, 0x41]),
      Buffer.from([0, 3, 0, 0xff, 0x41]),
    ]) {
      // Buffer is a valid Uint8Array subclass whose slice aliases its backing memory.
      // Mutating both directions proves ownership, independent of the decoder's copy API.
      const result = decodeFsResponse(wire);
      expect(result.variant).toBe("Read");
      if (result.variant !== "Read") throw new Error("Read vector changed");
      expect(result.bytes.constructor).toBe(Uint8Array);
      wire[2] = 99;
      expect(result.bytes).toEqual(new Uint8Array([0, 0xff, 0x41]));
      result.bytes[1] = 8;
      expect(Array.from(wire)).toEqual([0, 3, 99, 0xff, 0x41]);
    }
  });

  test("only the existing frame bound is enforced locally; native-sized overflow remains admissible", () => {
    // Native owns 8 MiB validation; a native ceiling+one still fits the 16 MiB frame.
    const bytes = new Uint8Array(8 * 1024 * 1024 + 1);
    expect(
      encodeFsRequest({ variant: "Write", path: "/p", bytes }).byteLength,
    ).toBeGreaterThan(bytes.byteLength);
    expect(() =>
      encodeFsRequest({
        variant: "Write",
        path: "/p",
        bytes: new Uint8Array(MAX_FRAME_LEN),
      }),
    ).toThrow("KELD-IPC-003");
  });

  test("Rust variant/field order mutations cannot match the independent semantic vector oracle", async () => {
    const body = /pub enum FsRequest \{([\s\S]*?)\n\}/.exec(fsSource)?.[1];
    if (!body) throw new Error("native request enum absent");
    const read = /    Read \{[\s\S]*?    \},/.exec(body)?.[0];
    const write = /    Write \{[\s\S]*?    \},/.exec(body)?.[0];
    if (!read || !write) throw new Error("native request variants absent");
    const swapped = fsSource.replace(
      body,
      body
        .replace(read, "__READ__")
        .replace(write, read)
        .replace("__READ__", write),
    );
    await withFsBinding(swapped, (binding) => {
      const vector = fsVectors.find(
        (candidate) => candidate.name === "read-path",
      );
      if (!vector) throw new Error("read-path vector absent");
      expect(binding.encodeFsRequest(semanticRequest(vector))).not.toEqual(
        vector.wire,
      );
    });
    const fieldOrder = fsSource.replace(
      "        path: String,\n        /// Bounded content bytes.\n        bytes: Vec<u8>,",
      "        bytes: Vec<u8>,\n        path: String,",
    );
    expect(fieldOrder).not.toBe(fsSource);
    await withFsBinding(fieldOrder, (binding) => {
      const vector = fsVectors.find(
        (candidate) => candidate.name === "write-binary",
      );
      if (!vector) throw new Error("write-binary vector absent");
      expect(binding.encodeFsRequest(semanticRequest(vector))).not.toEqual(
        vector.wire,
      );
    });
    const responseBody = /pub enum FsResponse \{([\s\S]*?)\n\}/.exec(
      fsSource,
    )?.[1];
    if (!responseBody) throw new Error("native response enum absent");
    const readResponse = /    Read \{[\s\S]*?    \},/.exec(responseBody)?.[0];
    if (!readResponse) throw new Error("Read response absent");
    const swappedResponse = responseBody
      .replace(readResponse, "__READ_RESPONSE__")
      .replace("    Write,", readResponse)
      .replace("__READ_RESPONSE__", "    Write,");
    await withFsBinding(
      fsSource.replace(responseBody, swappedResponse),
      (binding) => {
        const vector = fsVectors.find(
          (candidate) => candidate.name === "read-binary-result",
        );
        if (!vector) throw new Error("read result vector absent");
        expect(() => binding.decodeFsResponse(vector.wire)).toThrow(
          "KELD-IPC-003",
        );
      },
    );
  });
});

describe("native auth derive grammar", () => {
  const authSource = readFileSync(
    resolve(repositoryRoot, "crates/keld-native/src/auth/mod.rs"),
    "utf8",
  );
  const responseDeclaration =
    "#[derive(Clone, Serialize, Deserialize)]\npub enum AuthResponse {";

  test("actual Native Clone response renders the same wire binding as existing admitted derives", () => {
    expect(authSource).toContain(responseDeclaration);
    const rendered = renderAuthBinding(authSource);
    expect(rendered).toContain("expires_at: bigint");
    for (const derive of [
      "Serialize, Deserialize",
      "Debug, Serialize, Deserialize",
    ]) {
      const source = authSource.replace(
        responseDeclaration,
        `#[derive(${derive})]\npub enum AuthResponse {`,
      );
      expect(renderAuthBinding(source)).toBe(rendered);
    }
  });

  test("Clone admission still rejects serde attributes and unsupported derive lists", () => {
    expect(authSource).toContain(responseDeclaration);
    const mutations = [
      authSource.replace(
        "pub enum AuthResponse {",
        '#[serde(tag = "kind")]\npub enum AuthResponse {',
      ),
      authSource.replace(
        "pub enum AuthResponse {",
        '#[serde(\n    tag = "kind"\n)]\npub enum AuthResponse {',
      ),
      authSource.replace(
        "        expires_at: u64,",
        "        #[serde(skip)]\n        expires_at: u64,",
      ),
      authSource.replace(
        responseDeclaration,
        "#[derive(Clone, Serialize, Deserialize, Default)]\npub enum AuthResponse {",
      ),
      authSource.replace(
        responseDeclaration,
        "#[derive(Clone, Deserialize, Serialize)]\npub enum AuthResponse {",
      ),
      authSource.replace(
        responseDeclaration,
        "#[derive(Clone, Serialize)]\npub enum AuthResponse {",
      ),
    ];
    for (const source of mutations)
      expect(() => renderAuthBinding(source)).toThrow(/echo codegen:/);
  });
});

test("GH563 lifecycle generation retains old unit tags and appends only QuitRequested", () => {
  const source = readFileSync(
    resolve(import.meta.dir, "../../../../crates/keld-ipc/src/lifecycle.rs"),
    "utf8",
  );
  const rendered = renderRuntimeProcessBinding(source);
  expect(rendered).toContain("case 0:");
  expect(rendered).toContain('return "ready";');
  expect(rendered).toContain("case 1:");
  expect(rendered).toContain('return "last-window-closed";');
  expect(rendered).toContain("case 2:");
  expect(rendered).toContain('return "quit-requested";');
  const reordered = source
    .replace("    Ready,", "    TemporaryReady,")
    .replace("    LastWindowClosed,", "    Ready,")
    .replace("    TemporaryReady,", "    LastWindowClosed,");
  expect(() => renderRuntimeProcessBinding(reordered)).toThrow("append-only");
  expect(() =>
    renderRuntimeProcessBinding(
      source.replace(
        "    QuitRequested,",
        "    QuitRequested {\n        invented: u32,\n    },",
      ),
    ),
  ).toThrow();
});

test("lifecycle units retain their Rust tags across an appended structured event", () => {
  const events = [
    { name: "Ready", fields: [] },
    { name: "LastWindowClosed", fields: [] },
    { name: "QuitRequested", fields: [] },
    { name: "ReopenRequested", fields: [] },
    {
      name: "OpenFileRequested",
      fields: [{ name: "path", rustType: "String" as const }],
    },
    { name: "FutureUnit", fields: [] },
  ];
  const names = {
    Ready: "ready",
    LastWindowClosed: "last-window-closed",
    QuitRequested: "quit-requested",
    ReopenRequested: "reopen-requested",
    FutureUnit: "future-unit",
  };
  const output = renderLifecycleUnitEvents(events, names);
  expect(output.cases).toContain('case 3: return "reopen-requested";');
  expect(output.cases).not.toContain("case 4:");
  expect(output.cases).toContain('case 5: return "future-unit";');
  expect(output.names).toContain('"future-unit"');
  const { FutureUnit: _future, ...unapproved } = names;
  expect(() => renderLifecycleUnitEvents(events, unapproved)).toThrow(
    "unsupported lifecycle unit event FutureUnit",
  );
});
