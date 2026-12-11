// Readiness comes only from the actual native AppRegistered receipt.
// Querying its existing DOM adapter does not manufacture registration or a route.
(() => {
  let called = false;
  document.addEventListener("__keld_app_ready_data_v1", () => {
    if (called) return;
    called = true;
    window.electron.listenOnce("nativeProbe", (message) => {
      if (message !== "actual-native-event") {
        throw new Error("wrong original nativeProbe payload");
      }
    });
  });
  document.dispatchEvent(new CustomEvent("__keld_page_ready_query_v1"));
})();
