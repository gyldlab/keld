import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

const read = (file) => readFileSync(new URL(file, import.meta.url), "utf8");
const script = read("./boot_diagnostic.js").replace(
  "__KELD_BOOT_DIAGNOSTIC_COMMON__",
  `(${read("./boot_diagnostic_common.js")})`,
);

test("boot milestones survive the ordinary diagnostic report budget", () => {
  class Element {
    getAttribute() {
      return null;
    }
  }
  const reports = [];
  const document = new EventTarget();
  document.documentElement = new Element();
  document.readyState = "loading";
  const window = new EventTarget();
  window.webkit = {
    messageHandlers: {
      __keld_app_world: {
        postMessage: (body) => reports.push(JSON.parse(body).boot),
      },
    },
  };
  let notifyPage;
  const context = {
    document,
    window,
    Element,
    MutationObserver: class {
      constructor(notify) {
        notifyPage = notify;
      }
      observe() {}
      disconnect() {}
    },
    navigator: { userAgent: "Diagnostic test" },
    location: new URL("https://example.test"),
  };
  runInNewContext(script, context);
  context.__keldBootDiagnosticBind("0".repeat(32));
  for (let i = 0; i < 20; i++) {
    notifyPage();
    window.dispatchEvent(new Event("error"));
  }

  document.readyState = "interactive";
  document.dispatchEvent(new Event("DOMContentLoaded"));
  document.readyState = "complete";
  window.dispatchEvent(new Event("load"));

  assert.equal(reports.length, 16);
  assert.equal(reports[0].phase, "bound");
  assert.deepEqual(
    reports
      .slice(-2)
      .map(({ phase, dom_loaded, loaded }) => [phase, dom_loaded, loaded]),
    [
      ["dom", true, false],
      ["load", true, true],
    ],
  );
  assert(reports.some(({ phase }) => phase === "page"));
  assert(reports.some(({ phase }) => phase === "resource-error"));

  window.dispatchEvent(new Event("pagehide"));
  context.__keldBootDiagnosticBind("1".repeat(32));
  notifyPage();
  assert.equal(reports.length, 16);
});
