// Physical WebView2 document: one public KEL-142 numeric call, followed only
// by the actual original exposed sendMessage once its promise has settled.
(() => {
  let started = false;
  document.addEventListener("__keld_app_ready_data_v1", () => {
    if (started) return;
    started = true;
    const expected = document.documentElement.dataset.numericCase;
    const bytes = Uint8Array.from([
      11, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 17,
    ]);
    const reply = Uint8Array.from([
      14, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 45, 111, 107, 18,
    ]);
    // Two hostile page-world posts use the real WebView2 message transport.
    // Neither carries the current Host-minted credential. A page message
    // cannot mint an accepted native role or an extra application effect.
    const forged = (request, channel) =>
      window.chrome.webview.postMessage(
        JSON.stringify({
          v: 2,
          kind: "invoke",
          document: "00000000000000000000000000000000",
          request,
          channel,
          payload: Array.from(bytes),
        }),
      );
    forged(900, 1);
    forged(901, 2);
    const signal = () => {
      window.electron.listenOnce("nativeProbe", (message) => {
        if (message !== "actual-renderer-reply") {
          throw new Error("numeric post-result original callback mismatch");
        }
      });
      window.electron.sendMessage("nativeProbe", "actual-renderer-send");
    };
    window.keld.invoke(1, bytes).then(
      (actual) => {
        if (!["allow", "held"].includes(expected))
          throw new Error("denied Invoke unexpectedly resolved");
        if (
          !(actual instanceof Uint8Array) ||
          actual.length !== reply.length ||
          !actual.every((value, index) => value === reply[index])
        ) {
          throw new Error(
            "native Echo reply bytes differ from authenticated Bun handler",
          );
        }
        signal();
      },
      (error) => {
        const requiredCode =
          expected === "deny" ? "KELD-GUARD003" : "KELD-API-001";
        if (
          !["deny", "error"].includes(expected) ||
          !String(error).includes(requiredCode)
        ) {
          throw new Error(
            "numeric Invoke rejection differs from its exact Host or API error",
          );
        }
        signal();
      },
    );
  });
  document.dispatchEvent(new CustomEvent("__keld_page_ready_query_v1"));
})();
