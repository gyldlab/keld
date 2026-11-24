// Parse the exact test-only public BrowserWindow control handler with Bun's
// TypeScript parser. This never imports a provider or opens a native window.
// Its contract is syntax only; immutable provider approval is a separate gate.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const source = readFileSync(
  join(
    here,
    "../crates/keld-core/src/app_session/graph_contract/tests/public_original_request.rs",
  ),
  "utf8",
);
const begin = 'const PUBLIC_WINDOW_HANDLER: &str = r#"';
const close = '"#;';
if (source.split(begin).length !== 2) {
  throw new Error("public handler must be exactly one Rust raw literal");
}
const suffix = source.split(begin)[1];
if (!suffix || suffix.split(close).length !== 2) {
  throw new Error("public handler terminator is missing or duplicated");
}
const handler = suffix.split(close)[0];
const scaffold = [
  "async function observePublicRole(lines) {",
  "  for await (const command of lines) {",
  handler,
  '  } else if (command === "ROUTE_REQUEST_NEGATIVES") {',
  "    throw new Error('negative route is owned by existing W6 role');",
  "  }",
  "}",
  "}",
].join("\n");
const parser = new Bun.Transpiler({ loader: "ts", target: "bun" });
const compiled = parser.transformSync(scaffold);
if (
  !compiled.includes("new BrowserWindow") ||
  !compiled.includes("publicWindow.loadURL") ||
  !compiled.includes("ROUTE_PUBLIC_WINDOW")
) {
  throw new Error(
    "public constructor/loadURL disappeared from transpiled role",
  );
}
let mutantRefused = false;
try {
  parser.transformSync(
    scaffold.replace(
      "const pending = publicWindow.loadURL(request.uri);",
      "const pending = ;",
    ),
  );
} catch {
  mutantRefused = true;
}
if (!mutantRefused) {
  throw new Error("invalid public loadURL syntax mutant escaped parser");
}
console.log(
  "B2_PUBLIC_SDK_HANDLER_PARSE=PASS syntactic_mutant=RED native_auth=false",
);
