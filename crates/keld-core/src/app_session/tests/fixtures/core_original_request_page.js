// The callback is the original document's observable outcome, not a Bun test injection.
(() => {
  let started = false;
  document.addEventListener("__keld_app_ready_data_v1", () => {
    if (started) return;
    started = true;
    window.electron.request(
      { action: "actual-original-request", value: 17 },
      (response) => {
        if (response !== "original-main-response") {
          throw new Error("original request returned wrong mainResp value");
        }
        document.documentElement.setAttribute(
          "data-keld-request-receipt",
          "original-callback-consumed:original-main-response",
        );
      },
      () => {
        throw new Error("original request took error callback");
      },
    );
  });
  document.dispatchEvent(new CustomEvent("__keld_page_ready_query_v1"));
})();
