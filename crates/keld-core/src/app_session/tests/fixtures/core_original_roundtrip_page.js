// The page uses only its actual exposed preload Functions after AppRegistered.
(() => {
  let started = false;
  document.addEventListener("__keld_app_ready_data_v1", () => {
    if (started) return;
    started = true;
    window.electron.listenOnce("nativeProbe", (message) => {
      if (message !== "actual-renderer-reply") {
        throw new Error("wrong original roundtrip reply payload");
      }
    });
    window.electron.sendMessage("nativeProbe", "actual-renderer-send");
  });
  document.dispatchEvent(new CustomEvent("__keld_page_ready_query_v1"));
})();
