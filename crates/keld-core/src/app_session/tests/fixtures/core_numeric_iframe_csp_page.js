// Native Windows CSP negative. The unchanged frozen numeric fixture policy
// deliberately contains frame-src 'none'. Only a real browser-generated,
// trusted frame-src securitypolicyviolation permits the current public Echo.
// No iframe message, event or synthetic Host authority can be manufactured.
(() => {
  let started = false;
  let refused = false;
  const bytes = Uint8Array.from([
    11, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 17,
  ]);
  const reply = Uint8Array.from([
    14, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 45, 111, 107, 18,
  ]);
  document.addEventListener("securitypolicyviolation", (event) => {
    if (!started || refused) return;
    if (
      event.isTrusted !== true ||
      event.effectiveDirective !== "frame-src" ||
      !event.originalPolicy.includes("frame-src 'none'")
    )
      throw new Error("actual iframe denial did not preserve frozen CSP");
    refused = true;
    // This path is unreachable without a real Chromium frame-src violation.
    window.keld.invoke(1, bytes).then(
      (actual) => {
        if (
          !(actual instanceof Uint8Array) ||
          actual.length !== reply.length ||
          !actual.every((value, index) => value === reply[index])
        )
          throw new Error("healthy top-view Echo mismatch after iframe denial");
        window.electron.listenOnce("nativeProbe", (message) => {
          if (message !== "actual-renderer-reply")
            throw new Error("healthy original top-view callback mismatch");
        });
        window.electron.sendMessage("nativeProbe", "actual-renderer-send");
      },
      (error) => {
        throw new Error(
          "top-view Echo refused after real iframe CSP denial: " + error,
        );
      },
    );
  });
  document.addEventListener("__keld_app_ready_data_v1", () => {
    if (started) return;
    started = true;
    const frame = document.createElement("iframe");
    frame.src = "./foreign-frame.html";
    frame.id = "__keld_numeric_csp_foreign_frame";
    document.body.appendChild(frame);
  });
  document.dispatchEvent(new CustomEvent("__keld_page_ready_query_v1"));
})();
