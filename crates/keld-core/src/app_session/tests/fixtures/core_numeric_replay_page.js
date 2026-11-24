// Physical WebView2 A->B native negative, using the unchanged public Invoke.
// A: its real current Host credential is inside the normal numeric request.
// Test-only WV captures the actual sender-checked A COM callback BEFORE Core.
// B: one same-entry query distinguishes the successor after Host recommit.
// The held A COM args are delivered on B's UI turn through normal WV admission.
(() => {
  const successor = new URLSearchParams(location.search).has(
    "__keld_w1_replay_b",
  );
  const bytes = Uint8Array.from([
    11, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 17,
  ]);
  const reply = Uint8Array.from([
    14, 110, 97, 116, 105, 118, 101, 45, 101, 99, 104, 111, 45, 111, 107, 18,
  ]);
  let started = false;
  document.addEventListener("__keld_app_ready_data_v1", () => {
    if (started) return;
    started = true;

    if (!successor) {
      // Genuine document A sends a normally authenticated numeric CALL. Its
      // original native COM callback is held; pagehide may cancel its Promise.
      // No synthetic epoch, sender or Host authority is created.
      void window.keld.invoke(1, bytes).catch(() => {});
      return;
    }

    // B's public Invoke is HELD until the production paid-route Ready
    // notification, not merely a native commit or a page timer. The native
    // creating-STA completes the scheduled saved-A stale rejection before
    // dispatching this new WebMessageReceived. Core explicitly rejects a B
    // request if the scheduler's exact stale witness is not already set.
    // No new page-visible Host grant or test-only numeric bypass is exposed.
    window.keld.invoke(1, bytes).then(
      (actual) => {
        if (
          !(actual instanceof Uint8Array) ||
          actual.length !== reply.length ||
          !actual.every((value, index) => value === reply[index])
        ) {
          throw new Error(
            "current B Echo differs from authenticated Bun reply",
          );
        }
        window.electron.listenOnce("nativeProbe", (message) => {
          if (message !== "actual-renderer-reply")
            throw new Error("successor B original callback did not return");
        });
        window.electron.sendMessage("nativeProbe", "actual-renderer-send");
      },
      (error) => {
        throw new Error(
          "current B Echo refused after real delayed A callback: " + error,
        );
      },
    );
  });
  document.dispatchEvent(new CustomEvent("__keld_page_ready_query_v1"));
})();
