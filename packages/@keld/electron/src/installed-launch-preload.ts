/**
 * GH-1404 fixed installed pre-entry composition. This source is emitted intact
 * with its two owner modules under the same relative package layout.
 */
import { createRequire } from "node:module";
import { hostLaunchFacts } from "../../kipc/src/launch-facts.ts";
import { installMainProcessFacts } from "./process-facts.ts";

if (hostLaunchFacts?.kind !== "local-development") {
  throw Object.assign(
    new Error(
      "KELD-IPC-029: installed startup requires Host-validated local launch facts before application imports",
    ),
    { code: "KELD-IPC-029" },
  );
}

installMainProcessFacts(process, {
  resourcesPath: hostLaunchFacts.resourcesRoot,
});

// Bun looks for a package in every folder above the importer. Electron stops
// that search for require() at its resources folder (lib/node/init.ts). This
// rule does the same, and also for import. Code outside the application, such as an extension in the user's data,
// keeps its own packages. A path or a file: URL is the application's choice.
const applicationFiles = `${hostLaunchFacts.resourcesRoot}/`;
// Bun calls this rule again for a name with a dot that the rule itself resolves.
let resolving = false;
Bun.plugin({
  name: "keld-application-packages",
  setup(build) {
    build.onResolve(
      { filter: /^(?!file:|\/|\.\.?(\/|$))/ },
      ({ path, importer, kind }) => {
        if (resolving || !importer.startsWith(applicationFiles))
          return undefined;
        let found: string;
        resolving = true;
        try {
          // A package can give require() and import different files.
          found = kind.startsWith("require")
            ? createRequire(importer).resolve(path)
            : Bun.resolveSync(path, importer);
        } catch {
          return undefined; // Bun reports the missing package.
        } finally {
          resolving = false;
        }
        if (!found.startsWith("/") || found.startsWith(applicationFiles))
          return undefined;
        throw Object.assign(
          new Error(
            `Cannot find package "${path}" in this application. ${found} is outside it. Add the package to the application and build it again.`,
          ),
          // The code that Bun gives for a package that is missing.
          {
            code: kind.startsWith("require")
              ? "MODULE_NOT_FOUND"
              : "ERR_MODULE_NOT_FOUND",
          },
        );
      },
    );
  },
});
