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
// that search at its resources folder (lib/common/init.ts), and so does this
// rule. Code outside the application, such as an extension in the user's data,
// keeps its own packages. A path or a file: URL is the application's choice.
const applicationFiles = `${hostLaunchFacts.resourcesRoot}/`;
Bun.plugin({
  name: "keld-application-packages",
  setup(build) {
    build.onResolve({ filter: /^(?!file:)[^./]/ }, ({ path, importer }) => {
      if (!importer.startsWith(applicationFiles)) return undefined;
      let found: string;
      try {
        found = Bun.resolveSync(path, importer);
      } catch {
        try {
          // A package can have an entry for require() only.
          found = createRequire(importer).resolve(path);
        } catch {
          return undefined; // Bun reports the missing package.
        }
      }
      if (!found.startsWith("/") || found.startsWith(applicationFiles))
        return undefined;
      throw Object.assign(
        new Error(
          `Cannot find package "${path}" in this application. ${found} is outside it. Add the package to the application and build it again.`,
        ),
        { code: "MODULE_NOT_FOUND" },
      );
    });
  },
});
